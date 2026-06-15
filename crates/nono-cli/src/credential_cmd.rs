//! `nono credential` — manage API credentials in the system keystore.
//!
//! This is the user-facing front door for credential injection. The library
//! provides the keystore primitives (`store_secret`/`delete_secret`/
//! `secret_exists`/`load_secret_by_ref`); all policy and UX live here.
//!
//! The goal is to collapse the onboarding flow to:
//!
//! ```text
//! nono credential set openai          # paste the key once (no echo)
//! nono run --credential openai -- claude
//! ```
//!
//! without dropping to platform-specific tooling (`security
//! add-generic-password`, `secret-tool`, …). Service names are resolved
//! against the same built-in network policy and profile custom credentials
//! that `--credential <service>` uses, so the account written here is exactly
//! the account the proxy reads at run time.

use crate::cli::{
    CredentialArgs, CredentialCheckArgs, CredentialCommands, CredentialListArgs, CredentialRmArgs,
    CredentialSetArgs,
};
use crate::config::embedded::embedded_network_policy_json;
use crate::network_policy::{self, NetworkPolicy};
use crate::profile::{self, Profile};
use colored::Colorize;
use nono::keystore::DEFAULT_SERVICE;
use nono::{NonoError, Result};
use std::collections::BTreeMap;
use zeroize::{Zeroize, Zeroizing};

/// Run a `nono credential` subcommand.
pub fn run_credential(args: CredentialArgs) -> Result<()> {
    match args.command {
        CredentialCommands::Set(set_args) => run_set(set_args),
        CredentialCommands::List(list_args) => run_list(list_args),
        CredentialCommands::Rm(rm_args) => run_rm(rm_args),
        CredentialCommands::Check(check_args) => run_check(check_args),
    }
}

// ---------------------------------------------------------------------------
// Service / credential-reference resolution
// ---------------------------------------------------------------------------

/// How a credential reference is backed.
enum SourceKind {
    /// Stored in the nono system keystore under this account name.
    Keystore(String),
    /// Read from this environment variable when the proxy starts.
    Env(String),
    /// Managed by an external secret manager (human label + redacted display).
    External {
        label: &'static str,
        display: String,
    },
}

impl SourceKind {
    /// Short, value-free description for listings (e.g. "keystore: openai").
    fn describe(&self) -> String {
        match self {
            SourceKind::Keystore(account) => format!("keystore: {account}"),
            SourceKind::Env(var) => format!("env: {var}"),
            SourceKind::External { label, display } => format!("{label}: {display}"),
        }
    }
}

/// Classify a credential reference string into its backing source.
///
/// Mirrors the resolution order in `nono::keystore::load_secret_by_ref`: any
/// recognized URI scheme is an external/env source; everything else is a bare
/// keystore account name (service `nono`).
fn classify_ref(credential_ref: &str) -> SourceKind {
    if nono::is_env_uri(credential_ref) {
        let var = credential_ref
            .strip_prefix("env://")
            .unwrap_or(credential_ref)
            .to_string();
        SourceKind::Env(var)
    } else if nono::is_op_uri(credential_ref) {
        SourceKind::External {
            label: "1Password",
            display: nono::redact_op_uri(credential_ref),
        }
    } else if nono::is_bw_uri(credential_ref) {
        SourceKind::External {
            label: "Bitwarden",
            display: nono::redact_bw_uri(credential_ref),
        }
    } else if nono::is_apple_password_uri(credential_ref) {
        SourceKind::External {
            label: "Apple Passwords",
            display: nono::redact_apple_password_uri(credential_ref),
        }
    } else if nono::is_file_uri(credential_ref) {
        SourceKind::External {
            label: "file",
            display: nono::redact_file_uri(credential_ref),
        }
    } else if nono::is_keyring_uri(credential_ref) {
        SourceKind::External {
            label: "keyring",
            display: nono::redact_keyring_uri(credential_ref),
        }
    } else {
        SourceKind::Keystore(credential_ref.to_string())
    }
}

/// The credential reference(s) a service resolves to.
enum Resolved {
    /// Single reference (built-in route, or custom credential with a key).
    Single(String),
    /// OAuth2 client-credentials: separate client_id and client_secret refs.
    OAuth2 {
        client_id: String,
        client_secret: String,
    },
    /// Not a known service — treat the name verbatim as a keystore account.
    LiteralAccount(String),
}

/// Resolve a service name to the credential reference(s) the proxy would use.
///
/// Custom credentials from the (optional) profile take precedence over the
/// built-in network policy, matching `network_policy::resolve_credentials`.
fn resolve_service(service: &str, profile: Option<&Profile>, policy: &NetworkPolicy) -> Resolved {
    if let Some(p) = profile
        && let Some(cred) = p.network.custom_credentials.get(service)
    {
        if let Some(ref oauth) = cred.auth {
            return Resolved::OAuth2 {
                client_id: oauth.client_id.clone(),
                client_secret: oauth.client_secret.clone(),
            };
        }
        if let Some(ref key) = cred.credential_key {
            return Resolved::Single(key.clone());
        }
        // Validation guarantees one of `auth`/`credential_key`; fall through
        // defensively rather than panicking.
    }

    if let Some(cred) = policy.credentials.get(service) {
        // Built-in credential_key defaults to the service name (see
        // network_policy::resolve_credentials).
        let key = cred
            .credential_key
            .clone()
            .unwrap_or_else(|| service.to_string());
        return Resolved::Single(key);
    }

    Resolved::LiteralAccount(service.to_string())
}

/// Resolve the keystore account that `set`/`rm` should operate on.
///
/// Fails with actionable guidance when the service is not keystore-backed
/// (env var / external manager / OAuth2), since storing into the keystore for
/// those services would be silently ignored by the proxy.
fn resolve_write_account(
    service: &str,
    profile: Option<&Profile>,
    policy: &NetworkPolicy,
) -> Result<String> {
    match resolve_service(service, profile, policy) {
        Resolved::LiteralAccount(account) => Ok(account),
        Resolved::Single(credential_ref) => match classify_ref(&credential_ref) {
            SourceKind::Keystore(account) => Ok(account),
            SourceKind::Env(var) => Err(NonoError::ConfigParse(format!(
                "service '{service}' reads its credential from the ${var} environment \
                 variable, not the keystore. Export ${var} before running, or pass \
                 --account <NAME> to force a keystore entry."
            ))),
            SourceKind::External { label, display } => Err(NonoError::ConfigParse(format!(
                "service '{service}' is managed by {label} ({display}). Store it there, \
                 or pass --account <NAME> to force a keystore entry."
            ))),
        },
        Resolved::OAuth2 { .. } => Err(NonoError::ConfigParse(format!(
            "service '{service}' uses OAuth2 client credentials. Store each secret \
             under its own keystore account, e.g. `nono credential set {service}-client-secret \
             --account <NAME>`."
        ))),
    }
}

// ---------------------------------------------------------------------------
// set
// ---------------------------------------------------------------------------

fn run_set(args: CredentialSetArgs) -> Result<()> {
    let policy = load_policy()?;
    let profile = load_profile_opt(args.profile.as_deref())?;

    let account = match args.account {
        Some(account) => {
            let trimmed = account.trim();
            if trimmed.is_empty() {
                return Err(NonoError::ConfigParse(
                    "--account must not be empty".to_string(),
                ));
            }
            trimmed.to_string()
        }
        None => resolve_write_account(&args.service, profile.as_ref(), &policy)?,
    };

    let secret = prompt_secret(&format!(
        "Enter credential for keystore account '{}': ",
        account
    ))?;
    if secret.is_empty() {
        return Err(NonoError::ConfigParse(
            "no credential entered; nothing stored".to_string(),
        ));
    }

    let existed = nono::secret_exists(DEFAULT_SERVICE, &account).unwrap_or(false);
    nono::store_secret(DEFAULT_SERVICE, &account, &secret)?;

    let verb = if existed { "Updated" } else { "Stored" };
    println!(
        "{} {} credential in keystore account '{}'.",
        "✓".green(),
        verb,
        account.bold()
    );
    println!(
        "  Inject it with: {}",
        format!("nono run --credential {} -- <command>", args.service).dimmed()
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// list
// ---------------------------------------------------------------------------

/// A row in the `list` output.
struct ListRow {
    service: String,
    origin: &'static str,
    source: SourceKind,
    /// `Some(true/false)` when status is known; `None` when undeterminable
    /// (external managers — we do not invoke their CLIs just to list).
    available: Option<bool>,
}

fn run_list(args: CredentialListArgs) -> Result<()> {
    let policy = load_policy()?;
    let profile = load_profile_opt(args.profile.as_deref())?;

    // BTreeMap keeps the listing in stable alphabetical order.
    let mut services: BTreeMap<String, &'static str> = BTreeMap::new();
    for name in policy.credentials.keys() {
        services.insert(name.clone(), "built-in");
    }
    if let Some(ref p) = profile {
        for name in p.network.custom_credentials.keys() {
            // Custom credentials shadow built-ins.
            services.insert(name.clone(), "custom");
        }
    }

    let mut rows = Vec::with_capacity(services.len());
    for (service, origin) in services {
        match resolve_service(&service, profile.as_ref(), &policy) {
            Resolved::Single(credential_ref) | Resolved::LiteralAccount(credential_ref) => {
                let source = classify_ref(&credential_ref);
                let available = source_available(&source);
                rows.push(ListRow {
                    service,
                    origin,
                    source,
                    available,
                });
            }
            Resolved::OAuth2 {
                client_id,
                client_secret,
            } => {
                // Report the pair as available only when both halves resolve.
                let id_ok = source_available(&classify_ref(&client_id));
                let secret_ok = source_available(&classify_ref(&client_secret));
                let available = match (id_ok, secret_ok) {
                    (Some(a), Some(b)) => Some(a && b),
                    _ => None,
                };
                rows.push(ListRow {
                    service,
                    origin,
                    source: SourceKind::External {
                        label: "oauth2",
                        display: "client credentials".to_string(),
                    },
                    available,
                });
            }
        }
    }

    if args.json {
        print_list_json(&rows);
    } else {
        print_list_table(&rows);
    }
    Ok(())
}

/// Determine availability for a source without revealing the secret.
///
/// Returns `None` for external managers — we deliberately avoid invoking
/// `op`/`bw`/etc. just to render a listing.
fn source_available(source: &SourceKind) -> Option<bool> {
    match source {
        SourceKind::Keystore(account) => nono::secret_exists(DEFAULT_SERVICE, account).ok(),
        SourceKind::Env(var) => Some(std::env::var(var).is_ok()),
        SourceKind::External { .. } => None,
    }
}

fn print_list_table(rows: &[ListRow]) {
    if rows.is_empty() {
        println!("No credential services known.");
        return;
    }

    let service_w = rows
        .iter()
        .map(|r| r.service.len())
        .max()
        .unwrap_or(7)
        .max(7);
    let source_w = rows
        .iter()
        .map(|r| r.source.describe().len())
        .max()
        .unwrap_or(6)
        .max(6);

    println!(
        "{:<service_w$}  {:<8}  {:<source_w$}  {}",
        "SERVICE".bold(),
        "ORIGIN".bold(),
        "SOURCE".bold(),
        "STATUS".bold(),
    );
    for row in rows {
        let status = match row.available {
            Some(true) => "✓ available".green().to_string(),
            Some(false) => "✗ not set".red().to_string(),
            None => "— unknown".dimmed().to_string(),
        };
        println!(
            "{:<service_w$}  {:<8}  {:<source_w$}  {}",
            row.service,
            row.origin,
            row.source.describe(),
            status,
        );
    }
}

fn print_list_json(rows: &[ListRow]) {
    let entries: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let (source_type, source_detail) = match &row.source {
                SourceKind::Keystore(account) => ("keystore", account.clone()),
                SourceKind::Env(var) => ("env", var.clone()),
                SourceKind::External { label, display } => (*label, display.clone()),
            };
            serde_json::json!({
                "service": row.service,
                "origin": row.origin,
                "source_type": source_type,
                "source": source_detail,
                "available": row.available,
            })
        })
        .collect();
    let value = serde_json::Value::Array(entries);
    match serde_json::to_string_pretty(&value) {
        Ok(text) => println!("{text}"),
        Err(e) => eprintln!("nono: failed to serialize credential list: {e}"),
    }
}

// ---------------------------------------------------------------------------
// rm
// ---------------------------------------------------------------------------

fn run_rm(args: CredentialRmArgs) -> Result<()> {
    let policy = load_policy()?;
    let profile = load_profile_opt(args.profile.as_deref())?;

    let account = match args.account {
        Some(account) => {
            let trimmed = account.trim();
            if trimmed.is_empty() {
                return Err(NonoError::ConfigParse(
                    "--account must not be empty".to_string(),
                ));
            }
            trimmed.to_string()
        }
        None => resolve_write_account(&args.service, profile.as_ref(), &policy)?,
    };

    if !nono::secret_exists(DEFAULT_SERVICE, &account).unwrap_or(false) {
        println!(
            "{} No credential stored under keystore account '{}'.",
            "•".dimmed(),
            account
        );
        return Ok(());
    }

    if !args.yes && !confirm(&format!("Remove credential '{}' from keystore?", account))? {
        println!("Aborted.");
        return Ok(());
    }

    match nono::delete_secret(DEFAULT_SERVICE, &account) {
        Ok(()) => {
            println!(
                "{} Removed credential '{}' from keystore.",
                "✓".green(),
                account.bold()
            );
            Ok(())
        }
        Err(NonoError::SecretNotFound(_)) => {
            println!(
                "{} No credential stored under keystore account '{}'.",
                "•".dimmed(),
                account
            );
            Ok(())
        }
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// check
// ---------------------------------------------------------------------------

fn run_check(args: CredentialCheckArgs) -> Result<()> {
    let policy = load_policy()?;
    let profile = load_profile_opt(args.profile.as_deref())?;

    let ok = match resolve_service(&args.service, profile.as_ref(), &policy) {
        Resolved::Single(credential_ref) | Resolved::LiteralAccount(credential_ref) => {
            check_ref(&args.service, &credential_ref)
        }
        Resolved::OAuth2 {
            client_id,
            client_secret,
        } => {
            let id_ok = check_ref(&format!("{} (client_id)", args.service), &client_id);
            let secret_ok = check_ref(&format!("{} (client_secret)", args.service), &client_secret);
            id_ok && secret_ok
        }
    };

    if ok {
        Ok(())
    } else {
        // The ✗ diagnostic was already printed; exit non-zero without the
        // duplicated `nono:` error prefix.
        Err(NonoError::Cancelled("credential check failed".to_string()))
    }
}

/// Attempt to load a single credential reference and print a status line.
/// Returns whether the credential loaded. Never prints the secret value.
fn check_ref(label: &str, credential_ref: &str) -> bool {
    let source = classify_ref(credential_ref);
    match nono::load_secret_by_ref(DEFAULT_SERVICE, credential_ref) {
        Ok(_secret) => {
            println!(
                "{} {} loads ({})",
                "✓".green(),
                label.bold(),
                source.describe()
            );
            true
        }
        Err(NonoError::SecretNotFound(_)) => {
            println!(
                "{} {} not found ({})",
                "✗".red(),
                label.bold(),
                source.describe()
            );
            false
        }
        Err(e) => {
            println!("{} {} error: {}", "✗".red(), label.bold(), e);
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn load_policy() -> Result<NetworkPolicy> {
    network_policy::load_network_policy(embedded_network_policy_json())
}

fn load_profile_opt(name_or_path: Option<&str>) -> Result<Option<Profile>> {
    match name_or_path {
        Some(name) => Ok(Some(profile::load_profile(name)?)),
        None => Ok(None),
    }
}

/// Prompt for a secret on the terminal with echo disabled.
///
/// Falls back to plain line reading when stdin is not a TTY (e.g. piped
/// input), so the command remains scriptable. The raw read buffer is zeroized
/// before returning.
fn prompt_secret(prompt: &str) -> Result<Zeroizing<String>> {
    use std::io::{BufRead, Write};

    let mut stderr = std::io::stderr();
    write!(stderr, "{prompt}").map_err(NonoError::Io)?;
    stderr.flush().map_err(NonoError::Io)?;

    let _echo_guard = EchoGuard::disable();

    let mut buf = String::new();
    let read = std::io::stdin()
        .lock()
        .read_line(&mut buf)
        .map_err(NonoError::Io)?;

    // Echo was suppressed, so the user's Enter never produced a newline.
    let _ = writeln!(stderr);

    if read == 0 {
        return Err(NonoError::ConfigParse(
            "no input received on stdin".to_string(),
        ));
    }

    let secret = Zeroizing::new(buf.trim_end_matches(['\n', '\r']).to_string());
    buf.zeroize();
    Ok(secret)
}

/// Prompt for a yes/no confirmation. Defaults to "no" on empty input or EOF.
fn confirm(prompt: &str) -> Result<bool> {
    use std::io::{BufRead, Write};

    let mut stderr = std::io::stderr();
    write!(stderr, "{prompt} [y/N] ").map_err(NonoError::Io)?;
    stderr.flush().map_err(NonoError::Io)?;

    let mut line = String::new();
    let read = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(NonoError::Io)?;
    if read == 0 {
        return Ok(false);
    }
    let answer = line.trim().to_ascii_lowercase();
    Ok(matches!(answer.as_str(), "y" | "yes"))
}

/// RAII guard that disables terminal echo for the duration of a secret prompt
/// and restores the original settings on drop. A no-op when stdin is not a TTY.
struct EchoGuard {
    original: Option<nix::sys::termios::Termios>,
}

impl EchoGuard {
    fn disable() -> Self {
        use nix::sys::termios::{self, LocalFlags, SetArg};

        let stdin = std::io::stdin();
        let original = match termios::tcgetattr(&stdin) {
            Ok(t) => t,
            // Not a terminal (piped/redirected) — nothing to toggle.
            Err(_) => return Self { original: None },
        };

        let mut modified = original.clone();
        modified.local_flags.remove(LocalFlags::ECHO);
        if termios::tcsetattr(&stdin, SetArg::TCSANOW, &modified).is_err() {
            return Self { original: None };
        }
        Self {
            original: Some(original),
        }
    }
}

impl Drop for EchoGuard {
    fn drop(&mut self) {
        if let Some(ref original) = self.original {
            let stdin = std::io::stdin();
            let _ =
                nix::sys::termios::tcsetattr(&stdin, nix::sys::termios::SetArg::TCSANOW, original);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> NetworkPolicy {
        load_policy().expect("embedded policy must parse")
    }

    #[test]
    fn classify_bare_name_is_keystore() {
        match classify_ref("openai") {
            SourceKind::Keystore(account) => assert_eq!(account, "openai"),
            _ => panic!("expected keystore source"),
        }
    }

    #[test]
    fn classify_env_uri_extracts_var() {
        match classify_ref("env://OPENAI_API_KEY") {
            SourceKind::Env(var) => assert_eq!(var, "OPENAI_API_KEY"),
            _ => panic!("expected env source"),
        }
    }

    #[test]
    fn classify_op_uri_is_external_and_redacted() {
        match classify_ref("op://vault/item/field") {
            SourceKind::External { label, display } => {
                assert_eq!(label, "1Password");
                // The redacted form must not leak the item path verbatim.
                assert!(display.starts_with("op://"));
            }
            _ => panic!("expected external source"),
        }
    }

    #[test]
    fn builtin_openai_resolves_to_service_name_account() {
        // openai has no explicit credential_key, so it defaults to "openai".
        match resolve_service("openai", None, &policy()) {
            Resolved::Single(r) => assert_eq!(r, "openai"),
            _ => panic!("expected single ref"),
        }
    }

    #[test]
    fn builtin_anthropic_resolves_to_env_ref() {
        // anthropic is env-backed in the built-in policy.
        match resolve_service("anthropic", None, &policy()) {
            Resolved::Single(r) => match classify_ref(&r) {
                SourceKind::Env(var) => assert_eq!(var, "ANTHROPIC_API_KEY"),
                _ => panic!("expected env source for anthropic"),
            },
            _ => panic!("expected single ref"),
        }
    }

    #[test]
    fn unknown_service_is_literal_account() {
        match resolve_service("my-custom-thing", None, &policy()) {
            Resolved::LiteralAccount(a) => assert_eq!(a, "my-custom-thing"),
            _ => panic!("expected literal account"),
        }
    }

    #[test]
    fn write_account_for_keystore_service() {
        let account =
            resolve_write_account("openai", None, &policy()).expect("openai is keystore-backed");
        assert_eq!(account, "openai");
    }

    #[test]
    fn write_account_for_env_service_errors_with_guidance() {
        let err = resolve_write_account("anthropic", None, &policy())
            .expect_err("anthropic is env-backed and must not be a keystore write target");
        let msg = err.to_string();
        assert!(msg.contains("ANTHROPIC_API_KEY"), "got: {msg}");
        assert!(msg.contains("--account"), "got: {msg}");
    }

    #[test]
    fn write_account_for_unknown_service_uses_literal_name() {
        let account = resolve_write_account("my-thing", None, &policy())
            .expect("unknown service falls back to literal account");
        assert_eq!(account, "my-thing");
    }
}
