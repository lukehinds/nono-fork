//! SPIFFE / SPIRE workload identity integration for upstream authentication.
//!
//! This module lets a credential route authenticate to a SPIFFE-aware upstream
//! using an **X.509-SVID** (SPIFFE Verifiable Identity Document) without ever
//! exposing the SVID private key to the sandboxed agent.
//!
//! ## Threat model
//!
//! The proxy runs **unsandboxed** in the supervisor process; the sandboxed
//! child can only reach `localhost:<port>`. SVID material (the private key and
//! certificate) is read by the proxy from files the sandbox has no read
//! capability for. The agent never sees the key, never holds an mTLS identity,
//! and cannot talk to the SPIRE agent socket directly. This preserves the
//! proxy-mediated credential isolation model: identity stays outside the
//! sandbox, exactly like keystore-backed credentials and OAuth2 client secrets.
//!
//! ## SVID source
//!
//! SVIDs are sourced from PEM files on disk. This matches the standard
//! `spiffe-helper` deployment pattern, where SPIRE rotates the workload's
//! X.509-SVID, private key, and trust bundle to disk and the consuming process
//! reads them. Sourcing directly from the SPIRE Workload API (gRPC over a Unix
//! domain socket) is intentionally out of scope here — it would require pulling
//! a gRPC stack into the proxy — and is a natural future extension behind the
//! same [`X509SvidConfig`] surface.
//!
//! ## What the proxy enforces
//!
//! 1. **Client identity (mTLS):** the proxy presents the route's X.509-SVID as
//!    a TLS client certificate on the upstream connection.
//! 2. **Upstream identity verification:** the upstream's certificate must chain
//!    to the configured SPIFFE trust bundle **and** present a URI SAN whose
//!    SPIFFE ID is in the route's `authorized_upstream_ids` allow-list. SPIFFE
//!    deliberately authenticates on the URI SAN, not the DNS name, so the
//!    standard hostname check is replaced by SPIFFE ID pinning.

use crate::error::{ProxyError, Result};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;
use tracing::debug;
use zeroize::Zeroizing;

/// Maximum length of a full SPIFFE ID string. SPIFFE caps the trust domain at
/// 255 bytes; the overall ID has no hard limit in the spec, but a generous
/// cap bounds parsing work and rejects obviously malformed input.
const MAX_SPIFFE_ID_LEN: usize = 2048;

/// Maximum trust-domain length per the SPIFFE ID specification.
const MAX_TRUST_DOMAIN_LEN: usize = 255;

// ────────────────────────────────────────────────────────────────────────────
// Configuration
// ────────────────────────────────────────────────────────────────────────────

/// Per-route SPIFFE configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpiffeRouteConfig {
    /// X.509-SVID mTLS configuration. When set, the proxy authenticates to the
    /// upstream with the SVID and pins the upstream's SPIFFE ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x509_svid: Option<X509SvidConfig>,
}

impl SpiffeRouteConfig {
    /// `true` if this route configures any active SPIFFE behaviour.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.x509_svid.is_some()
    }
}

/// X.509-SVID mTLS configuration for a route.
///
/// All three PEM paths are read by the proxy at startup. They must live outside
/// the sandbox's read capabilities so the agent cannot exfiltrate the key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct X509SvidConfig {
    /// Path to the PEM file holding the workload's X.509-SVID: the leaf
    /// certificate followed by any intermediate certificates.
    pub svid_cert: String,

    /// Path to the PEM file holding the SVID private key (PKCS#8 / SEC1 / PKCS#1).
    pub svid_key: String,

    /// Path to the PEM file holding the SPIFFE trust bundle — the trust
    /// domain's root CA certificate(s) — used to verify the upstream.
    pub trust_bundle: String,

    /// Allow-list of SPIFFE IDs the upstream is permitted to present.
    ///
    /// The upstream's leaf certificate must carry a URI SAN whose SPIFFE ID
    /// exactly matches one of these. Must be non-empty: an empty allow-list
    /// would accept any identity that merely chains to the trust bundle, which
    /// defeats the purpose of SPIFFE authentication.
    pub authorized_upstream_ids: Vec<String>,
}

// ────────────────────────────────────────────────────────────────────────────
// SpiffeId
// ────────────────────────────────────────────────────────────────────────────

/// A validated SPIFFE ID of the form `spiffe://<trust-domain>/<path>`.
///
/// Validation follows the SPIFFE ID specification:
/// - scheme is exactly `spiffe`;
/// - the trust domain is non-empty, at most 255 bytes, and contains only
///   lowercase letters, digits, `.`, `-`, and `_`;
/// - the path is a sequence of non-empty segments, each containing only
///   letters, digits, `.`, `-`, and `_`, with no `.`/`..` segments and no
///   empty segments (so no `//` and no trailing `/`);
/// - there is no userinfo, port, query, or fragment.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpiffeId {
    trust_domain: String,
    /// Path including the leading `/`, or empty when the ID has no path.
    path: String,
}

impl SpiffeId {
    /// Parse and validate a SPIFFE ID string.
    ///
    /// # Errors
    ///
    /// Returns [`ProxyError::Config`] describing the first validation failure.
    pub fn parse(input: &str) -> Result<Self> {
        if input.len() > MAX_SPIFFE_ID_LEN {
            return Err(cfg(format!("SPIFFE ID exceeds {MAX_SPIFFE_ID_LEN} bytes")));
        }

        let rest = input
            .strip_prefix("spiffe://")
            .ok_or_else(|| cfg(format!("SPIFFE ID '{input}' must start with 'spiffe://'")))?;

        // Split trust domain from path at the first '/'.
        let (trust_domain, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };

        if trust_domain.is_empty() {
            return Err(cfg(format!(
                "SPIFFE ID '{input}' has an empty trust domain"
            )));
        }
        if trust_domain.len() > MAX_TRUST_DOMAIN_LEN {
            return Err(cfg(format!(
                "SPIFFE ID '{input}' trust domain exceeds {MAX_TRUST_DOMAIN_LEN} bytes"
            )));
        }
        if !trust_domain.bytes().all(is_trust_domain_byte) {
            return Err(cfg(format!(
                "SPIFFE ID '{input}' trust domain contains invalid characters \
                 (allowed: lowercase letters, digits, '.', '-', '_')"
            )));
        }

        // Userinfo and port are rejected implicitly: `is_trust_domain_byte`
        // excludes ':' and '@', so `user@host` and `host:port` authorities fail
        // the trust-domain charset check above.

        if !path.is_empty() {
            validate_path(input, path)?;
        }

        Ok(Self {
            trust_domain: trust_domain.to_string(),
            path: path.to_string(),
        })
    }

    /// The trust domain portion (without the `spiffe://` scheme).
    #[must_use]
    pub fn trust_domain(&self) -> &str {
        &self.trust_domain
    }

    /// The path portion, including the leading `/`, or `""` when absent.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl std::fmt::Display for SpiffeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "spiffe://{}{}", self.trust_domain, self.path)
    }
}

/// Valid trust-domain bytes: lowercase ASCII letters, digits, `.`, `-`, `_`.
fn is_trust_domain_byte(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
}

/// Valid path-segment bytes: ASCII letters (any case), digits, `.`, `-`, `_`.
fn is_path_segment_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_')
}

/// Validate the path component (which always begins with `/`).
fn validate_path(input: &str, path: &str) -> Result<()> {
    // Path begins with '/'; splitting on '/' yields a leading empty element we
    // skip. Any other empty element means '//' or a trailing '/'.
    let mut segments = path.split('/');
    // Discard the leading empty segment from the initial '/'.
    let _ = segments.next();

    let mut saw_segment = false;
    for segment in segments {
        saw_segment = true;
        if segment.is_empty() {
            return Err(cfg(format!(
                "SPIFFE ID '{input}' has an empty path segment (no '//' or trailing '/')"
            )));
        }
        if segment == "." || segment == ".." {
            return Err(cfg(format!(
                "SPIFFE ID '{input}' path segment '{segment}' is not allowed"
            )));
        }
        if !segment.bytes().all(is_path_segment_byte) {
            return Err(cfg(format!(
                "SPIFFE ID '{input}' path segment '{segment}' contains invalid characters \
                 (allowed: letters, digits, '.', '-', '_')"
            )));
        }
    }

    // A path of exactly "/" has no segments — reject it as malformed.
    if !saw_segment {
        return Err(cfg(format!("SPIFFE ID '{input}' has a trailing '/'")));
    }
    Ok(())
}

fn cfg(msg: String) -> ProxyError {
    ProxyError::Config(msg)
}

// ────────────────────────────────────────────────────────────────────────────
// Upstream SPIFFE ID verifier
// ────────────────────────────────────────────────────────────────────────────

/// A rustls [`ServerCertVerifier`] that authenticates the upstream by SPIFFE ID.
///
/// The chain is validated against the SPIFFE trust bundle, then the leaf's URI
/// SAN is parsed as a SPIFFE ID and checked against an allow-list. The standard
/// DNS hostname check is intentionally **not** performed: SPIFFE authenticates
/// on identity, not network name.
#[derive(Debug)]
pub struct SpiffeServerCertVerifier {
    roots: rustls::RootCertStore,
    supported_algs: WebPkiSupportedAlgorithms,
    authorized_ids: HashSet<SpiffeId>,
}

impl SpiffeServerCertVerifier {
    /// Build a verifier from trust-bundle roots, the provider's supported
    /// signature algorithms, and the set of permitted upstream SPIFFE IDs.
    #[must_use]
    pub fn new(
        roots: rustls::RootCertStore,
        supported_algs: WebPkiSupportedAlgorithms,
        authorized_ids: HashSet<SpiffeId>,
    ) -> Self {
        Self {
            roots,
            supported_algs,
            authorized_ids,
        }
    }
}

impl ServerCertVerifier for SpiffeServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        // 1. Cryptographically validate the chain to the SPIFFE trust bundle.
        let parsed = ParsedCertificate::try_from(end_entity)?;
        rustls::client::verify_server_cert_signed_by_trust_anchor(
            &parsed,
            &self.roots,
            intermediates,
            now,
            self.supported_algs.all,
        )?;

        // 2. Enforce the upstream SPIFFE ID — NOT the DNS hostname.
        let presented = extract_spiffe_ids(end_entity)?;
        if presented.is_empty() {
            debug!("upstream certificate has no SPIFFE ID (URI SAN); rejecting");
            return Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ));
        }
        if presented.iter().any(|id| self.authorized_ids.contains(id)) {
            Ok(ServerCertVerified::assertion())
        } else {
            debug!(
                "upstream SPIFFE ID(s) {:?} not in authorized set",
                presented
                    .iter()
                    .map(SpiffeId::to_string)
                    .collect::<Vec<_>>()
            );
            Err(rustls::Error::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.supported_algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.supported_algs)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.supported_algs.supported_schemes()
    }
}

/// Extract every SPIFFE ID carried in the certificate's URI SAN entries.
///
/// URI SANs that are not valid SPIFFE IDs are skipped (not fatal): a cert may
/// legitimately carry unrelated URIs. Returns a `rustls::Error` only when the
/// certificate itself cannot be parsed.
fn extract_spiffe_ids(
    cert: &CertificateDer<'_>,
) -> std::result::Result<Vec<SpiffeId>, rustls::Error> {
    let (_, parsed) = x509_parser::parse_x509_certificate(cert.as_ref())
        .map_err(|_| rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding))?;

    let san = parsed
        .subject_alternative_name()
        .map_err(|_| rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding))?;

    let mut ids = Vec::new();
    if let Some(san) = san {
        for name in &san.value.general_names {
            if let x509_parser::extensions::GeneralName::URI(uri) = name
                && let Ok(id) = SpiffeId::parse(uri)
            {
                ids.push(id);
            }
        }
    }
    Ok(ids)
}

// ────────────────────────────────────────────────────────────────────────────
// SVID loading and connector construction
// ────────────────────────────────────────────────────────────────────────────

/// An X.509-SVID mTLS connector plus the workload's own SPIFFE ID.
///
/// `spiffe_id` is the identity the proxy presents to the upstream, extracted
/// from the SVID leaf for audit and logging. It carries no key material.
pub struct X509SvidConnector {
    /// TLS connector configured with the SVID client cert and SPIFFE verifier.
    pub connector: tokio_rustls::TlsConnector,
    /// The workload's own SPIFFE ID, taken from the SVID leaf certificate.
    pub spiffe_id: SpiffeId,
}

impl std::fmt::Debug for X509SvidConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("X509SvidConnector")
            .field("spiffe_id", &self.spiffe_id.to_string())
            .finish()
    }
}

/// Build an mTLS [`tokio_rustls::TlsConnector`] from an [`X509SvidConfig`].
///
/// Loads the SVID certificate chain, private key, and trust bundle from disk,
/// validates the configured upstream SPIFFE IDs, and wires up the SPIFFE-aware
/// server verifier. Returns the connector together with the workload's own
/// SPIFFE ID (from the SVID leaf) for audit context.
///
/// # Errors
///
/// Returns [`ProxyError::Config`] for missing/invalid files, an empty or
/// malformed `authorized_upstream_ids`, or an SVID leaf without a SPIFFE ID.
pub fn build_x509_svid_connector(cfg: &X509SvidConfig) -> Result<X509SvidConnector> {
    if cfg.authorized_upstream_ids.is_empty() {
        return Err(ProxyError::Config(
            "spiffe.x509_svid.authorized_upstream_ids must list at least one SPIFFE ID; \
             an empty allow-list would accept any identity that chains to the trust bundle"
                .to_string(),
        ));
    }

    let mut authorized_ids = HashSet::new();
    for id in &cfg.authorized_upstream_ids {
        authorized_ids.insert(SpiffeId::parse(id)?);
    }

    // Load the SVID certificate chain (leaf + intermediates).
    let cert_pem = read_pem(&cfg.svid_cert, "SVID certificate")?;
    let cert_chain: Vec<CertificateDer<'static>> =
        CertificateDer::pem_slice_iter(cert_pem.as_ref())
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| {
                ProxyError::Config(format!(
                    "failed to parse SVID certificate '{}': {e}",
                    cfg.svid_cert
                ))
            })?;
    let leaf = cert_chain.first().ok_or_else(|| {
        ProxyError::Config(format!(
            "SVID certificate file '{}' contains no certificates",
            cfg.svid_cert
        ))
    })?;

    // The workload's own SPIFFE ID, for audit/logging.
    let own_ids = extract_spiffe_ids(leaf).map_err(|_| {
        ProxyError::Config(format!(
            "failed to parse SVID leaf certificate '{}'",
            cfg.svid_cert
        ))
    })?;
    let spiffe_id = own_ids.into_iter().next().ok_or_else(|| {
        ProxyError::Config(format!(
            "SVID leaf certificate '{}' has no SPIFFE ID (URI SAN)",
            cfg.svid_cert
        ))
    })?;

    // Load the SVID private key.
    let key_pem = read_pem(&cfg.svid_key, "SVID private key")?;
    let private_key = rustls::pki_types::PrivateKeyDer::from_pem_slice(key_pem.as_ref()).map_err(
        |e| match e {
            rustls::pki_types::pem::Error::NoItemsFound => ProxyError::Config(format!(
                "SVID private key file '{}' contains no valid PEM private key",
                cfg.svid_key
            )),
            _ => ProxyError::Config(format!(
                "failed to parse SVID private key '{}': {e}",
                cfg.svid_key
            )),
        },
    )?;

    // Load the trust bundle into a root store.
    let bundle_pem = read_pem(&cfg.trust_bundle, "SPIFFE trust bundle")?;
    let mut roots = rustls::RootCertStore::empty();
    let bundle_certs: Vec<CertificateDer<'static>> =
        CertificateDer::pem_slice_iter(bundle_pem.as_ref())
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| {
                ProxyError::Config(format!(
                    "failed to parse SPIFFE trust bundle '{}': {e}",
                    cfg.trust_bundle
                ))
            })?;
    if bundle_certs.is_empty() {
        return Err(ProxyError::Config(format!(
            "SPIFFE trust bundle '{}' contains no certificates",
            cfg.trust_bundle
        )));
    }
    for cert in bundle_certs {
        roots.add(cert).map_err(|e| {
            ProxyError::Config(format!(
                "invalid certificate in SPIFFE trust bundle '{}': {e}",
                cfg.trust_bundle
            ))
        })?;
    }

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = Arc::new(SpiffeServerCertVerifier::new(
        roots,
        provider.signature_verification_algorithms,
        authorized_ids,
    ));

    let mut tls_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| ProxyError::Config(format!("TLS config error: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(cert_chain, private_key)
        .map_err(|e| {
            ProxyError::Config(format!(
                "invalid SVID certificate/key pair ('{}', '{}'): {e}",
                cfg.svid_cert, cfg.svid_key
            ))
        })?;

    // Disable TLS session resumption so the SVID client certificate is always
    // re-presented on every handshake (TLS 1.3 PSK resumption can otherwise
    // skip the CertificateRequest). Same rationale as the mTLS route path.
    tls_config.resumption = rustls::client::Resumption::disabled();

    debug!(
        "built X.509-SVID connector for workload identity {} ({} authorized upstream IDs)",
        spiffe_id,
        cfg.authorized_upstream_ids.len()
    );

    Ok(X509SvidConnector {
        connector: tokio_rustls::TlsConnector::from(Arc::new(tls_config)),
        spiffe_id,
    })
}

/// Read a PEM file into zeroizing storage with clear, security-relevant errors.
fn read_pem(path: &str, label: &str) -> Result<Zeroizing<Vec<u8>>> {
    std::fs::read(path)
        .map(Zeroizing::new)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                ProxyError::Config(format!("{label} file not found: '{path}'"))
            }
            std::io::ErrorKind::PermissionDenied => ProxyError::Config(format!(
                "{label} permission denied: '{path}' (check that nono can read this file)"
            )),
            _ => ProxyError::Config(format!("failed to read {label} '{path}': {e}")),
        })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    // ── SpiffeId parsing ─────────────────────────────────────────────────

    #[test]
    fn parse_basic_id() {
        let id = SpiffeId::parse("spiffe://example.org/workload/api").unwrap();
        assert_eq!(id.trust_domain(), "example.org");
        assert_eq!(id.path(), "/workload/api");
        assert_eq!(id.to_string(), "spiffe://example.org/workload/api");
    }

    #[test]
    fn parse_trust_domain_only() {
        let id = SpiffeId::parse("spiffe://example.org").unwrap();
        assert_eq!(id.trust_domain(), "example.org");
        assert_eq!(id.path(), "");
        assert_eq!(id.to_string(), "spiffe://example.org");
    }

    #[test]
    fn parse_allows_dash_dot_underscore_in_segments() {
        let id = SpiffeId::parse("spiffe://ex-am_ple.org/ns/spire-agent_1.0").unwrap();
        assert_eq!(id.path(), "/ns/spire-agent_1.0");
    }

    #[test]
    fn reject_wrong_scheme() {
        assert!(SpiffeId::parse("https://example.org/x").is_err());
        assert!(SpiffeId::parse("spiffe:/example.org").is_err());
        assert!(SpiffeId::parse("example.org/x").is_err());
    }

    #[test]
    fn reject_empty_trust_domain() {
        assert!(SpiffeId::parse("spiffe:///path").is_err());
        assert!(SpiffeId::parse("spiffe://").is_err());
    }

    #[test]
    fn reject_uppercase_trust_domain() {
        // Trust domain must be lowercase per the SPIFFE spec.
        assert!(SpiffeId::parse("spiffe://Example.org/x").is_err());
    }

    #[test]
    fn reject_port_and_userinfo_in_authority() {
        // ':' and '@' are not valid trust-domain bytes.
        assert!(SpiffeId::parse("spiffe://example.org:8443/x").is_err());
        assert!(SpiffeId::parse("spiffe://user@example.org/x").is_err());
    }

    #[test]
    fn reject_double_slash_and_trailing_slash() {
        assert!(SpiffeId::parse("spiffe://example.org//a").is_err());
        assert!(SpiffeId::parse("spiffe://example.org/a/").is_err());
        assert!(SpiffeId::parse("spiffe://example.org/").is_err());
    }

    #[test]
    fn reject_dot_segments() {
        assert!(SpiffeId::parse("spiffe://example.org/./a").is_err());
        assert!(SpiffeId::parse("spiffe://example.org/../a").is_err());
    }

    #[test]
    fn reject_query_and_fragment() {
        assert!(SpiffeId::parse("spiffe://example.org/a?b=c").is_err());
        assert!(SpiffeId::parse("spiffe://example.org/a#frag").is_err());
    }

    #[test]
    fn reject_overlong_id() {
        let long = format!("spiffe://example.org/{}", "a".repeat(MAX_SPIFFE_ID_LEN));
        assert!(SpiffeId::parse(&long).is_err());
    }

    #[test]
    fn reject_overlong_trust_domain() {
        let td = "a".repeat(MAX_TRUST_DOMAIN_LEN + 1);
        assert!(SpiffeId::parse(&format!("spiffe://{td}/x")).is_err());
    }

    #[test]
    fn spiffe_id_equality_and_hashing() {
        let a = SpiffeId::parse("spiffe://example.org/a").unwrap();
        let b = SpiffeId::parse("spiffe://example.org/a").unwrap();
        let c = SpiffeId::parse("spiffe://example.org/b").unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);

        let mut set = HashSet::new();
        set.insert(a);
        assert!(set.contains(&b));
        assert!(!set.contains(&c));
    }

    // ── Config serde ─────────────────────────────────────────────────────

    #[test]
    fn x509_svid_config_roundtrip() {
        let json = r#"{
            "svid_cert": "/run/spire/svid.pem",
            "svid_key": "/run/spire/svid.key",
            "trust_bundle": "/run/spire/bundle.pem",
            "authorized_upstream_ids": ["spiffe://example.org/upstream"]
        }"#;
        let cfg: X509SvidConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.svid_cert, "/run/spire/svid.pem");
        assert_eq!(cfg.authorized_upstream_ids.len(), 1);

        let serialized = serde_json::to_string(&cfg).unwrap();
        let back: X509SvidConfig = serde_json::from_str(&serialized).unwrap();
        assert_eq!(cfg, back);
    }

    #[test]
    fn spiffe_route_config_unknown_field_rejected() {
        let json = r#"{ "x509_svid": null, "bogus": true }"#;
        assert!(serde_json::from_str::<SpiffeRouteConfig>(json).is_err());
    }

    #[test]
    fn spiffe_route_config_is_active() {
        let inactive = SpiffeRouteConfig { x509_svid: None };
        assert!(!inactive.is_active());
        let active = SpiffeRouteConfig {
            x509_svid: Some(X509SvidConfig {
                svid_cert: "c".into(),
                svid_key: "k".into(),
                trust_bundle: "b".into(),
                authorized_upstream_ids: vec!["spiffe://example.org/u".into()],
            }),
        };
        assert!(active.is_active());
    }

    // ── build_x509_svid_connector validation ─────────────────────────────

    #[test]
    fn build_connector_rejects_empty_authorized_ids() {
        let cfg = X509SvidConfig {
            svid_cert: "/tmp/none".into(),
            svid_key: "/tmp/none".into(),
            trust_bundle: "/tmp/none".into(),
            authorized_upstream_ids: vec![],
        };
        let err = build_x509_svid_connector(&cfg).unwrap_err().to_string();
        assert!(
            err.contains("authorized_upstream_ids"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn build_connector_rejects_invalid_authorized_id() {
        let cfg = X509SvidConfig {
            svid_cert: "/tmp/none".into(),
            svid_key: "/tmp/none".into(),
            trust_bundle: "/tmp/none".into(),
            authorized_upstream_ids: vec!["not-a-spiffe-id".into()],
        };
        assert!(build_x509_svid_connector(&cfg).is_err());
    }

    #[test]
    fn build_connector_reports_missing_svid_file() {
        let cfg = X509SvidConfig {
            svid_cert: "/nonexistent/svid.pem".into(),
            svid_key: "/nonexistent/svid.key".into(),
            trust_bundle: "/nonexistent/bundle.pem".into(),
            authorized_upstream_ids: vec!["spiffe://example.org/upstream".into()],
        };
        let err = build_x509_svid_connector(&cfg).unwrap_err().to_string();
        assert!(
            err.contains("SVID certificate file not found"),
            "unexpected error: {err}"
        );
    }

    // ── End-to-end verifier behaviour (real certificates via rcgen) ──────

    use rcgen::string::Ia5String;
    use rcgen::{
        BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
        SanType,
    };

    fn provider_algs() -> WebPkiSupportedAlgorithms {
        rustls::crypto::ring::default_provider().signature_verification_algorithms
    }

    /// A minted CA plus a leaf certificate signed by it, all in DER, along with
    /// the leaf private key PEM and CA PEM for the connector test.
    struct MintedChain {
        ca_pem: String,
        leaf_pem: String,
        leaf_key_pem: String,
        ca_der: Vec<u8>,
        leaf_der: Vec<u8>,
    }

    /// Mint a CA and a server leaf carrying `uri_san` as a URI SAN (if any).
    fn mint(uri_san: Option<&str>) -> MintedChain {
        let ca_key = KeyPair::generate().unwrap();
        let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca_cert = ca_params.self_signed(&ca_key).unwrap();
        let ca_pem = ca_cert.pem();
        let ca_der = ca_cert.der().to_vec();
        let issuer = Issuer::new(ca_params, ca_key);

        let leaf_key = KeyPair::generate().unwrap();
        let mut leaf_params = CertificateParams::new(Vec::<String>::new()).unwrap();
        leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        if let Some(uri) = uri_san {
            leaf_params.subject_alt_names = vec![SanType::URI(Ia5String::try_from(uri).unwrap())];
        }
        let leaf_cert = leaf_params.signed_by(&leaf_key, &issuer).unwrap();

        MintedChain {
            ca_pem,
            leaf_pem: leaf_cert.pem(),
            leaf_key_pem: leaf_key.serialize_pem(),
            ca_der,
            leaf_der: leaf_cert.der().to_vec(),
        }
    }

    fn verifier_with(ca_der: &[u8], authorized: &[&str]) -> SpiffeServerCertVerifier {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(CertificateDer::from(ca_der.to_vec())).unwrap();
        let ids = authorized
            .iter()
            .map(|s| SpiffeId::parse(s).unwrap())
            .collect();
        SpiffeServerCertVerifier::new(roots, provider_algs(), ids)
    }

    fn verify(
        v: &SpiffeServerCertVerifier,
        leaf_der: &[u8],
    ) -> std::result::Result<(), rustls::Error> {
        let end = CertificateDer::from(leaf_der.to_vec());
        v.verify_server_cert(
            &end,
            &[],
            &ServerName::try_from("upstream.local").unwrap(),
            &[],
            UnixTime::now(),
        )
        .map(|_| ())
    }

    #[test]
    fn verifier_accepts_authorized_spiffe_id() {
        let m = mint(Some("spiffe://example.org/upstream"));
        let v = verifier_with(&m.ca_der, &["spiffe://example.org/upstream"]);
        assert!(verify(&v, &m.leaf_der).is_ok());
    }

    #[test]
    fn verifier_rejects_unauthorized_spiffe_id() {
        let m = mint(Some("spiffe://example.org/evil"));
        let v = verifier_with(&m.ca_der, &["spiffe://example.org/upstream"]);
        assert!(verify(&v, &m.leaf_der).is_err());
    }

    #[test]
    fn verifier_rejects_cert_without_spiffe_id() {
        let m = mint(None);
        let v = verifier_with(&m.ca_der, &["spiffe://example.org/upstream"]);
        assert!(verify(&v, &m.leaf_der).is_err());
    }

    #[test]
    fn verifier_rejects_untrusted_chain() {
        // Leaf has the right SPIFFE ID but is signed by a CA not in the bundle.
        let leaf_chain = mint(Some("spiffe://example.org/upstream"));
        let other_ca = mint(Some("spiffe://example.org/whatever"));
        let v = verifier_with(&other_ca.ca_der, &["spiffe://example.org/upstream"]);
        assert!(verify(&v, &leaf_chain.leaf_der).is_err());
    }

    #[test]
    fn build_connector_succeeds_with_valid_svid() {
        let m = mint(Some("spiffe://example.org/workload"));
        let dir = tempfile::tempdir().unwrap();
        let cert = dir.path().join("svid.pem");
        let key = dir.path().join("svid.key");
        let bundle = dir.path().join("bundle.pem");
        std::fs::write(&cert, &m.leaf_pem).unwrap();
        std::fs::write(&key, &m.leaf_key_pem).unwrap();
        std::fs::write(&bundle, &m.ca_pem).unwrap();

        let cfg = X509SvidConfig {
            svid_cert: cert.to_string_lossy().into_owned(),
            svid_key: key.to_string_lossy().into_owned(),
            trust_bundle: bundle.to_string_lossy().into_owned(),
            authorized_upstream_ids: vec!["spiffe://example.org/upstream".into()],
        };
        let built = build_x509_svid_connector(&cfg).expect("connector should build");
        assert_eq!(built.spiffe_id.to_string(), "spiffe://example.org/workload");
    }

    #[test]
    fn build_connector_rejects_svid_without_spiffe_id() {
        let m = mint(None);
        let dir = tempfile::tempdir().unwrap();
        let cert = dir.path().join("svid.pem");
        let key = dir.path().join("svid.key");
        let bundle = dir.path().join("bundle.pem");
        std::fs::write(&cert, &m.leaf_pem).unwrap();
        std::fs::write(&key, &m.leaf_key_pem).unwrap();
        std::fs::write(&bundle, &m.ca_pem).unwrap();

        let cfg = X509SvidConfig {
            svid_cert: cert.to_string_lossy().into_owned(),
            svid_key: key.to_string_lossy().into_owned(),
            trust_bundle: bundle.to_string_lossy().into_owned(),
            authorized_upstream_ids: vec!["spiffe://example.org/upstream".into()],
        };
        let err = build_x509_svid_connector(&cfg).unwrap_err().to_string();
        assert!(err.contains("no SPIFFE ID"), "unexpected error: {err}");
    }
}
