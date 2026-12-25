//! Persistent storage for OAuth 3LO tokens.
//!
//! Strategy: prefer OS keychain (macOS Keychain / Linux Secret Service /
//! Windows Credential Manager) via `keyring-core`. Fall back to a 0600-mode
//! JSON file at `~/.config/atlassian-cli/credentials.json` for environments
//! without a working keychain (CI, headless servers).
//!
//! On every `save` we clear the same key from the other backend so reads
//! are unambiguous.

use anyhow::{Context, Result};
use keyring_core::{Entry, Error as KeyringError, get_default_store, set_default_store};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const KEYRING_SERVICE: &str = "atlassian-cli";

/// Whether a store may consult the OS keychain.
///
/// A value rather than a reading of the environment, for the same reason a
/// store's fallback file is a path rather than a derivation of one: it decides
/// which backends a store has, and a caller that must not reach this machine's
/// must be able to say so. `TokenStore::new` is where the machine's answer is
/// taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeychainAccess {
    Allowed,
    /// `ATLASSIAN_NO_KEYCHAIN` is set. A session stored before the flag is
    /// still in there and every operation says so rather than reporting the
    /// file store's answer as the whole of it.
    Forbidden,
}

impl KeychainAccess {
    pub fn as_str(self) -> &'static str {
        match self {
            KeychainAccess::Allowed => "allowed",
            KeychainAccess::Forbidden => "forbidden",
        }
    }

    /// What this machine allows.
    ///
    /// On a desktop OS the keychain prompts with a GUI dialog that blocks
    /// indefinitely in a headless or AI-agent session; the opt-out is explicit
    /// (no heuristic auto-detection) so those callers can skip it. Blank / `0`
    /// / `false` count as unset, consistent with the project's blank-value
    /// policy for the rest of the env surface.
    pub fn from_env() -> Self {
        // `.ok()` folds `VarError::NotUnicode` in with `NotPresent`, as
        // `config::non_blank_env` does: bytes that are not UTF-8 are none of
        // the values below, and reading them as unset leaves the keychain in
        // play rather than silently suppressing it on malformed input.
        Self::from_opt_out(std::env::var("ATLASSIAN_NO_KEYCHAIN").ok().as_deref())
    }

    /// Pure parsing of the opt-out value, split out so it is testable without
    /// mutating process-global env (which would race the parallel test runner).
    fn from_opt_out(value: Option<&str>) -> Self {
        let set = value
            .map(|v| {
                let v = v.trim();
                !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false")
            })
            .unwrap_or(false);
        if set { Self::Forbidden } else { Self::Allowed }
    }
}

/// What the keychain did, in the terms this tool reasons about.
///
/// `keyring_core::Error` describes what went wrong; the three places that
/// consult the keychain each ask a different question of it — "should I use the
/// file instead", "did clearing this entry work", "may I conclude nothing is
/// stored". Answering those from the foreign enum meant one shared reading, and
/// narrowing it for one caller kept changing what another was entitled to
/// assume. These variants are the answers instead, produced in one place, so a
/// caller matches its own question and the compiler enumerates the rest.
enum Keychain<T> {
    Done(T),
    /// The store holds nothing for this profile.
    Empty,
    /// Not consulted: `ATLASSIAN_NO_KEYCHAIN` forbids it. A session stored
    /// before the flag was set may still be in there.
    Forbidden,
    /// This build carries no credential store, so nothing was ever written to
    /// one here — the only outcome from which absence may be concluded.
    Absent,
    /// A store exists and did not answer. Says nothing about what it holds.
    Unreachable(String),
}

impl<T> std::fmt::Display for Keychain<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Keychain::Done(_) => f.write_str("done"),
            Keychain::Empty => f.write_str("no entry"),
            Keychain::Forbidden => f.write_str("ATLASSIAN_NO_KEYCHAIN is set"),
            Keychain::Absent => f.write_str("no credential store in this build"),
            Keychain::Unreachable(reason) => f.write_str(reason),
        }
    }
}

/// Run a keychain operation off the async runtime and classify what came back.
///
/// Native stores expose a sync API and the Linux backend blocks on async I/O
/// internally, so each call is isolated on a blocking thread and the tokio
/// reactor stays free.
///
/// The one place `keyring_core::Error` is read. Operations that address a
/// single entry go through [`TokenStore::keyring_op`]; a search addresses the
/// service instead, so it comes here directly rather than through an entry it
/// has no profile for.
///
/// Nothing store-shaped may be carried back out. An `Entry` looks like data and
/// is not: on Linux, reading one blocks its thread until the session bus
/// answers, and the connection is served by this runtime, so a read on one of
/// its workers can wait for itself. Whatever a caller needs from an entry is
/// read inside `op`.
async fn keychain<T, F>(access: KeychainAccess, op: F) -> Keychain<T>
where
    F: FnOnce() -> std::result::Result<T, KeyringError> + Send + 'static,
    T: Send + 'static,
{
    if access == KeychainAccess::Forbidden {
        return Keychain::Forbidden;
    }
    tokio::task::spawn_blocking(move || {
        if let Err(reason) = ensure_store_installed() {
            return if HAS_NATIVE_STORE {
                Keychain::Unreachable(reason)
            } else {
                Keychain::Absent
            };
        }
        match op() {
            Ok(value) => Keychain::Done(value),
            Err(KeyringError::NoEntry) => Keychain::Empty,
            Err(e) => Keychain::Unreachable(e.to_string()),
        }
    })
    .await
    .unwrap_or_else(|join_err| Keychain::Unreachable(join_err.to_string()))
}

/// Where the persisted tokens for the active profile currently live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenStorageBackend {
    Keyring,
    File,
}

impl TokenStorageBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            TokenStorageBackend::Keyring => "keychain",
            TokenStorageBackend::File => "file",
        }
    }
}

/// Result of a successful `TokenStore::load`. Carries both the credential
/// material and the backend it was read from so callers don't have to
/// re-query storage to display provenance.
#[derive(Debug, Clone)]
pub struct LoadedTokens {
    pub tokens: TokenSet,
    pub backend: TokenStorageBackend,
}

/// Tokens held in memory. Secrets wrapped in `SecretString` to prevent
/// accidental leaks via `Debug`/`Display`.
#[derive(Clone)]
pub struct TokenSet {
    pub access_token: SecretString,
    pub refresh_token: Option<SecretString>,
    /// Absolute expiry as Unix seconds. Use `is_expired_with_buffer` for checks.
    pub expires_at_unix: i64,
    pub scopes: Vec<String>,
    pub cloud_id: Option<String>,
}

impl std::fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenSet")
            .field("access_token", &"<redacted>")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("expires_at_unix", &self.expires_at_unix)
            .field("scopes", &self.scopes)
            .field("cloud_id", &self.cloud_id)
            .finish()
    }
}

impl TokenSet {
    /// Returns true if `expires_at` is within `buffer_secs` of now.
    /// Defensive: tokens within the buffer should be refreshed proactively
    /// rather than failing mid-pagination.
    pub fn is_expired_with_buffer(&self, buffer_secs: i64) -> bool {
        let now = now_unix();
        self.expires_at_unix.saturating_sub(buffer_secs) <= now
    }

    /// Seconds until the token's official expiry (negative if already past).
    pub fn seconds_until_expiry(&self) -> i64 {
        self.expires_at_unix - now_unix()
    }
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize)]
struct OnDisk {
    access_token: String,
    refresh_token: Option<String>,
    expires_at_unix: i64,
    scopes: Vec<String>,
    cloud_id: Option<String>,
}

impl From<&TokenSet> for OnDisk {
    fn from(t: &TokenSet) -> Self {
        Self {
            access_token: t.access_token.expose_secret().to_string(),
            refresh_token: t
                .refresh_token
                .as_ref()
                .map(|s| s.expose_secret().to_string()),
            expires_at_unix: t.expires_at_unix,
            scopes: t.scopes.clone(),
            cloud_id: t.cloud_id.clone(),
        }
    }
}

impl From<OnDisk> for TokenSet {
    fn from(d: OnDisk) -> Self {
        Self {
            access_token: SecretString::new(d.access_token.into()),
            refresh_token: d.refresh_token.map(|s| SecretString::new(s.into())),
            expires_at_unix: d.expires_at_unix,
            scopes: d.scopes,
            cloud_id: d.cloud_id,
        }
    }
}

/// Per-profile token store. Construction does NOT touch the backend —
/// I/O happens on `save` / `load` / `delete`.
#[derive(Debug, Clone)]
pub struct TokenStore {
    profile: String,
    file_path: PathBuf,
    keychain: KeychainAccess,
}

impl TokenStore {
    /// The store this machine uses: both backends as the machine has them.
    pub fn new(profile: impl Into<String>) -> Result<Self> {
        Ok(Self {
            profile: profile.into(),
            file_path: default_file_path()?,
            keychain: KeychainAccess::from_env(),
        })
    }

    /// A store whose backends are named rather than derived, so a caller
    /// holding an installation's paths uses those instead of the machine's.
    pub fn at(profile: impl Into<String>, file_path: PathBuf, keychain: KeychainAccess) -> Self {
        Self {
            profile: profile.into(),
            file_path,
            keychain,
        }
    }

    /// The profile these tokens belong to.
    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// Whether this store has the keychain among its backends, for a caller
    /// reporting what it did not reach. The same value every operation here
    /// acts on, not a second reading of the environment.
    pub fn keychain(&self) -> KeychainAccess {
        self.keychain
    }

    /// Save tokens. Tries keyring first; on any error falls back to the 0600
    /// file.
    ///
    /// The other backend is then cleared so a later read cannot find an older
    /// session first — but the save itself has already committed, so a clear
    /// that fails is reported and not raised. Returning an error there would
    /// tell an operator their login failed when they are logged in.
    pub async fn save(&self, tokens: &TokenSet) -> Result<TokenStorageBackend> {
        let on_disk = OnDisk::from(tokens);
        let json = serde_json::to_string(&on_disk).context("Failed to serialize tokens")?;

        let keyring_json = json.clone();
        match self
            .keyring_op(move |e| e.set_password(&keyring_json))
            .await
        {
            Keychain::Done(()) => {
                if let Err(e) = self.file_operation(|store| store.file_delete()).await {
                    // What the file holds is exactly what could not be read, so
                    // this says the clear failed and no more. The keychain is
                    // read first, so anything left there is shadowed anyway.
                    tracing::warn!(
                        "Saved to the keychain, but the file store could not be cleared for \
                         '{}' ({e:#}).",
                        self.profile
                    );
                }
                Ok(TokenStorageBackend::Keyring)
            }
            outcome => {
                tracing::debug!("Keyring save unavailable ({outcome}), using the file store");
                self.file_operation(move |store| store.file_save(&json))
                    .await?;
                if let Keychain::Unreachable(reason) =
                    self.keyring_op(|e| e.delete_credential()).await
                {
                    // `load` reads the keychain first, so a session left there
                    // wins over the one just written. Clearing it needs
                    // whatever made it unreachable fixed first.
                    tracing::warn!(
                        "Saved to the file store, but the keychain would not drop what it holds \
                         for '{}' ({reason}). If it had a session, that one is read first — run \
                         `auth logout` once the keychain answers.",
                        self.profile
                    );
                }
                Ok(TokenStorageBackend::File)
            }
        }
    }

    /// Load tokens. Checks keyring first, then file, and reports the backend
    /// the answer came from.
    ///
    /// `Ok(None)` means neither holds a session, which only a keychain that
    /// answered can establish. One that would not answer is an error naming
    /// its reason.
    pub async fn load(&self) -> Result<Option<LoadedTokens>> {
        let outcome = self.keyring_op(|e| e.get_password()).await;
        if let Keychain::Done(json) = &outcome {
            let on_disk: OnDisk = serde_json::from_str(json)
                .context("Corrupted token entry in keyring (re-run `auth login`)")?;
            return Ok(Some(LoadedTokens {
                tokens: on_disk.into(),
                backend: TokenStorageBackend::Keyring,
            }));
        }
        if !matches!(outcome, Keychain::Empty) {
            tracing::debug!("Keyring read unavailable ({outcome}), trying the file");
        }
        if let Some(tokens) = self.file_load()? {
            return Ok(Some(LoadedTokens {
                tokens,
                backend: TokenStorageBackend::File,
            }));
        }
        // The file holds nothing. Whether that is the whole answer is the
        // keychain's to say: a locked one has not reported an absence, and
        // answering `None` here is what turns it into "no session stored —
        // run `auth login`", advice that replaces a session rather than
        // reaching the one that is there.
        match outcome {
            Keychain::Unreachable(reason) => Err(anyhow::anyhow!(
                "The keychain would not answer for profile '{}' ({reason}), so whether a session \
                 is stored there is unknown. Unlock it and retry, set ATLASSIAN_NO_KEYCHAIN=1 to \
                 use the file store alone, or run `atlassian-cli auth login` if there is no \
                 session to reach.",
                self.profile
            )),
            _ => Ok(None),
        }
    }

    /// Delete this profile's tokens from both backends.
    ///
    /// A keychain that holds nothing, that this build has none of, or that the
    /// opt-out forbade looking in leaves nothing this call can delete and is
    /// success. A keychain that exists and would not answer — locked, a prompt
    /// denied, a session bus out of reach — is a failure, and reporting it as
    /// success is how `auth logout` and `self uninstall` came to say a token
    /// was gone while it was still there.
    pub async fn delete(&self) -> Result<()> {
        // Both, and neither conditional on the other: whichever half fails, the
        // other still holds a token, and skipping it leaves that one behind on
        // exactly the machines where the first half is the broken one. The file
        // still refuses a path it will not rewrite — it just no longer takes
        // the keychain with it.
        let file = self.file_operation(|store| store.file_delete()).await;
        let keyring = match self.keyring_op(|e| e.delete_credential()).await {
            Keychain::Done(()) | Keychain::Empty | Keychain::Forbidden | Keychain::Absent => Ok(()),
            Keychain::Unreachable(reason) => Err(anyhow::anyhow!(
                "Failed to clear the keychain entry for '{}': {reason}",
                self.profile
            )),
        };

        match (file, keyring) {
            (Ok(()), Ok(())) => Ok(()),
            (Err(e), Ok(())) | (Ok(()), Err(e)) => Err(e),
            (Err(file), Err(keyring)) => Err(anyhow::anyhow!("{file:#}; and {keyring:#}")),
        }
    }

    /// Run one operation against this profile's entry.
    async fn keyring_op<T, F>(&self, op: F) -> Keychain<T>
    where
        F: FnOnce(&Entry) -> std::result::Result<T, KeyringError> + Send + 'static,
        T: Send + 'static,
    {
        let profile = self.profile.clone();
        keychain(self.keychain, move || {
            Entry::new(KEYRING_SERVICE, &profile).and_then(|entry| op(&entry))
        })
        .await
    }

    async fn file_operation<F>(&self, operation: F) -> Result<()>
    where
        F: FnOnce(Self) -> Result<()> + Send + 'static,
    {
        let store = self.clone();
        tokio::task::spawn_blocking(move || operation(store))
            .await
            .context("Credentials file operation failed to complete")?
    }

    fn file_save(&self, json_for_profile: &str) -> Result<()> {
        let parent = self
            .file_path
            .parent()
            .context("credentials file path has no parent")?;
        fs::create_dir_all(parent).context("Failed to create credentials directory")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }

        let _lock = lock_credentials_file(&self.file_path)?
            .context("Credentials directory disappeared before saving")?;
        owned_credentials_file(&self.file_path)?;
        // Not `unwrap_or_default`: a file that will not parse still holds the
        // other profiles, and writing over it would take them.
        let mut all = self.file_read_all()?;
        let parsed: OnDisk = serde_json::from_str(json_for_profile)
            .context("Internal: failed to round-trip on-disk token JSON")?;
        all.insert(self.profile.clone(), parsed);

        let mut tmp = tempfile::NamedTempFile::new_in(parent)
            .context("Failed to create credentials tmpfile")?;
        let buf = serde_json::to_vec_pretty(&all).context("Failed to serialize credentials")?;
        tmp.write_all(&buf)
            .context("Failed to write credentials tmpfile")?;
        // Reported, not raised. The rename below still lands the tokens, and
        // by the time a refresh reaches here the refresh token it replaces is
        // already spent — so failing the save on a filesystem whose `fsync`
        // does not work would lose the session rather than protect it.
        if let Err(e) = tmp.as_file().sync_all() {
            tracing::warn!(
                "Credentials for '{}' were written but not flushed to disk ({e}); they may not \
                 survive a crash.",
                self.profile
            );
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = tmp
                .as_file()
                .set_permissions(fs::Permissions::from_mode(0o600));
        }

        tmp.persist(&self.file_path)
            .context("Failed to atomically replace credentials file")?;
        Ok(())
    }

    fn file_load(&self) -> Result<Option<TokenSet>> {
        let all = self.file_read_all()?;
        Ok(all.into_iter().find_map(|(p, d)| {
            if p == self.profile {
                Some(d.into())
            } else {
                None
            }
        }))
    }

    fn file_delete(&self) -> Result<()> {
        // A file that cannot be read still holds whatever is in it, so calling
        // that a cleared session is the same lie as swallowing a keychain that
        // refused.
        // Before the lookup, not after it: a link whose target is gone or not
        // mounted reads as an empty map, so a profile that is in fact stored
        // there is "not found", nothing is written or unlinked, and the call
        // reports a cleared session. The target comes back with the token.
        if !owned_credentials_file(&self.file_path)? {
            return Ok(());
        }
        let Some(_lock) = lock_credentials_file(&self.file_path)? else {
            return Ok(());
        };
        owned_credentials_file(&self.file_path)?;
        let mut all = self.file_read_all()?;
        if all.remove(&self.profile).is_some() {
            if all.is_empty() {
                remove_credentials_file_unlocked(&self.file_path)?;
            } else {
                let parent = self
                    .file_path
                    .parent()
                    .context("credentials file path has no parent")?;
                let mut tmp = tempfile::NamedTempFile::new_in(parent)
                    .context("Failed to create credentials tmpfile")?;
                let buf =
                    serde_json::to_vec_pretty(&all).context("Failed to serialize credentials")?;
                tmp.write_all(&buf)
                    .context("Failed to write credentials tmpfile")?;
                // Raised here, unlike on the save path. A save that aborts
                // discards tokens the server has already rotated to, so there
                // the flush is reported; a delete that aborts leaves the file
                // exactly as it was, and "cleared" is a claim about a session
                // being gone. Unflushed, the rename can land over contents
                // that were never written, so the name a token was removed
                // from carries whatever a crash left behind it.
                tmp.as_file()
                    .sync_all()
                    .context("Failed to flush the rewritten credentials file")?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = tmp
                        .as_file()
                        .set_permissions(fs::Permissions::from_mode(0o600));
                }
                tmp.persist(&self.file_path)?;
            }
        }
        Ok(())
    }

    fn file_read_all(&self) -> Result<HashMap<String, OnDisk>> {
        read_all_from(&self.file_path)
    }
}

/// Whether the fallback token file is there, refusing a path that is not the
/// regular file this tool writes.
///
/// The file is rewritten and removed whole. Through a symlink the rewrite
/// replaces the link and the unlink removes the link, so either way every token
/// stays readable at the far end while the call reports them cleared.
fn owned_credentials_file(path: &std::path::Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => {
            Err(anyhow::Error::from(e).context(format!("Failed to read credentials file {path:?}")))
        }
        Ok(meta) if meta.file_type().is_file() => Ok(true),
        Ok(_) => anyhow::bail!(
            "Credentials file {path:?} is not a regular file, so clearing it would leave the \
             tokens it names readable where it points"
        ),
    }
}

/// Remove the fallback token file, reporting whether there was one.
pub fn remove_credentials_file(path: &std::path::Path) -> Result<bool> {
    if !owned_credentials_file(path)? {
        return Ok(false);
    }
    let Some(_lock) = lock_credentials_file(path)? else {
        return Ok(false);
    };
    remove_credentials_file_unlocked(path)
}

fn remove_credentials_file_unlocked(path: &std::path::Path) -> Result<bool> {
    if !owned_credentials_file(path)? {
        return Ok(false);
    }
    fs::remove_file(path).with_context(|| format!("Failed to remove credentials file {path:?}"))?;
    Ok(true)
}

/// Hold the exclusive lock every change to the token file takes, or `None`
/// where the directory that would hold it does not exist.
///
/// The lock is a file of its own, because the token file is replaced by a
/// rename and a lock on it would go with the old contents. It holds no
/// credentials and is never deleted: a process still holding the deleted file
/// and one that created its successor would each believe they had the lock, and
/// the later save would drop the other's tokens.
fn lock_credentials_file(path: &std::path::Path) -> Result<Option<fs::File>> {
    let mut name = path.as_os_str().to_os_string();
    name.push(".lock");
    let lock_path = PathBuf::from(name);
    match fs::symlink_metadata(&lock_path) {
        Ok(meta) if !meta.file_type().is_file() => {
            anyhow::bail!("Credentials lock {lock_path:?} is not a regular file");
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(e).context("Failed to inspect credentials lock");
        }
        _ => {}
    }
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let file = match options.open(&lock_path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("Failed to open credentials lock"),
    };
    anyhow::ensure!(
        file.metadata()?.is_file(),
        "Credentials lock {lock_path:?} is not a regular file"
    );
    file.lock().context("Failed to lock credentials file")?;
    Ok(Some(file))
}

fn read_all_from(file_path: &std::path::Path) -> Result<HashMap<String, OnDisk>> {
    // The path's own shape decides whether there is a store here, because the
    // read cannot: through a symlink whose target is away, `read_to_string`
    // answers `NotFound` about the target, and calling that an empty store
    // reports no session for one that comes back with the volume. Not
    // `owned_credentials_file` — a link to a live file stays readable, it is
    // only rewriting and removing one that is refused.
    match fs::symlink_metadata(file_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(e) => {
            return Err(anyhow::Error::from(e)
                .context(format!("Failed to read credentials file {file_path:?}")));
        }
        Ok(_) => {}
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(file_path) {
            let mode = meta.permissions().mode();
            if mode & 0o077 != 0 {
                tracing::warn!(
                    "Credentials file {:?} has too-permissive mode {:o}; recommend chmod 600",
                    file_path,
                    mode
                );
            }
        }
    }
    let raw = fs::read_to_string(file_path)
        .with_context(|| format!("Failed to read credentials file {file_path:?}"))?;
    serde_json::from_str(&raw).with_context(|| {
        format!(
            "Failed to parse credentials file {file_path:?} — it is not rewritten over, because \
             it still holds whatever sessions it names; remove it to start over"
        )
    })
}

/// How completely the keychain could say which profiles it holds tokens for.
///
/// Carried rather than collapsed into the list, because "these are the profiles
/// with tokens" is a claim only one of these variants supports. A caller that
/// reports the list as exhaustive on any other is telling the user their
/// credentials are gone when they may not be — and only `Unsupported` lets a
/// caller conclude there was nothing there to begin with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyringEnumeration {
    /// The store listed its entries, so its side of the answer is complete.
    Listed,
    /// `ATLASSIAN_NO_KEYCHAIN` forbids touching the keychain at all.
    Skipped,
    /// This build carries no credential store, so nothing was ever written to
    /// one here.
    Unsupported,
    Failed(String),
}

impl KeyringEnumeration {
    /// Why the keychain could not be listed, where it said.
    pub fn reason(&self) -> Option<&str> {
        match self {
            KeyringEnumeration::Failed(reason) => Some(reason),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            KeyringEnumeration::Listed => "listed",
            KeyringEnumeration::Skipped => "skipped",
            KeyringEnumeration::Unsupported => "unsupported",
            KeyringEnumeration::Failed(_) => "failed",
        }
    }
}

/// The profiles this machine holds OAuth tokens for.
#[derive(Debug)]
pub struct StoredProfiles {
    pub profiles: BTreeSet<String>,
    pub keyring: KeyringEnumeration,
    /// Why the fallback file could not be read, where it could not. Whatever it
    /// holds is still there and none of it is named in `profiles`.
    pub file_error: Option<String>,
}

/// Ask both backends which profiles they hold tokens for.
///
/// The file store is a profile-keyed map, so its keys are its whole answer when
/// it can be read at all. The keychain answers through a search whose spec each
/// store defines for itself, so what comes back is narrowed rather than
/// trusted: only entries that name this service are kept, and one that will not
/// name itself makes the listing incomplete. Both halves report how complete
/// they are beside the list rather than folded into it.
pub async fn stored_profiles(
    credentials_file: Option<&std::path::Path>,
    keychain_access: KeychainAccess,
) -> StoredProfiles {
    let mut profiles = BTreeSet::new();
    // `None` is a location this installation could not work out, not an empty
    // file: reading a bare `credentials.json` would take whatever the working
    // directory happens to hold and report its profiles as this one's.
    let file_error = match credentials_file {
        None => Some("the credentials file location is unknown (no home directory)".to_string()),
        Some(path) => match read_all_from(path) {
            Ok(all) => {
                profiles.extend(all.into_keys());
                None
            }
            Err(e) => Some(format!("{e:#}")),
        },
    };

    let keyring = match keychain(keychain_access, || {
        let (key, value) = search_spec();
        let entries = Entry::search(&HashMap::from([(key, value.as_str())]))?;
        let mut named = BTreeSet::new();
        let mut unnamed = 0usize;
        for entry in &entries {
            match entry.get_specifiers() {
                Some((service, user)) if service == KEYRING_SERVICE => {
                    named.insert(user);
                }
                // Another service's entry, which a store that searches by
                // name rather than by attribute returns alongside ours.
                Some(_) => {}
                None => unnamed += 1,
            }
        }
        Ok((named, unnamed))
    })
    .await
    {
        Keychain::Done((named, unnamed)) => {
            profiles.extend(named);
            if unnamed == 0 {
                KeyringEnumeration::Listed
            } else {
                KeyringEnumeration::Failed(format!(
                    "the keychain holds {unnamed} entries that would not say which profile they \
                     belong to"
                ))
            }
        }
        Keychain::Empty => KeyringEnumeration::Listed,
        Keychain::Forbidden => KeyringEnumeration::Skipped,
        Keychain::Absent => KeyringEnumeration::Unsupported,
        Keychain::Unreachable(reason) => KeyringEnumeration::Failed(reason),
    };

    StoredProfiles {
        profiles,
        keyring,
        file_error,
    }
}

/// Install the platform-native credential store as the keyring-core default,
/// unless an embedder or test has already configured one. Idempotent: the
/// first successful call wins; on failure, the same error surfaces on every
/// subsequent call so the file fallback engages deterministically.
fn ensure_store_installed() -> std::result::Result<(), String> {
    static INIT: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    INIT.get_or_init(|| {
        if get_default_store().is_some() {
            return Ok(());
        }
        install_store().map_err(|e| e.to_string())
    })
    .clone()
}

/// Whether a credential store is compiled into this build. A fact of the
/// target, so where it is false nothing was ever written to a keychain here.
const HAS_NATIVE_STORE: bool = cfg!(any(
    target_os = "macos",
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd"
));

#[cfg(target_os = "macos")]
fn install_store() -> std::result::Result<(), KeyringError> {
    set_default_store(apple_native_keyring_store::keychain::Store::new()?);
    Ok(())
}

#[cfg(target_os = "windows")]
fn install_store() -> std::result::Result<(), KeyringError> {
    set_default_store(windows_native_keyring_store::Store::new()?);
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn install_store() -> std::result::Result<(), KeyringError> {
    set_default_store(zbus_secret_service_keyring_store::Store::new()?);
    Ok(())
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd"
)))]
fn install_store() -> std::result::Result<(), KeyringError> {
    Err(KeyringError::NotSupportedByStore(
        "no native keyring store on this platform".into(),
    ))
}

/// How this tool's entries are addressed to the store's search.
///
/// Each store defines its own search vocabulary and rejects a key it does not
/// know, so the spec is declared here beside the stores rather than at the one
/// call site, where it would be one platform's spelling standing in for all of
/// them. It only narrows what comes back: `stored_profiles` keeps the entries
/// whose own specifiers name this service, so a store that matches more
/// loosely, or not at all, still yields the same answer.
#[cfg(target_os = "windows")]
fn search_spec() -> (&'static str, String) {
    // The Credential Manager has no attributes to match on, so the store
    // searches target names by regex and composes them as `{user}.{service}`.
    ("pattern", format!(r"\.{KEYRING_SERVICE}$"))
}

#[cfg(not(target_os = "windows"))]
fn search_spec() -> (&'static str, String) {
    ("service", KEYRING_SERVICE.to_string())
}

/// The name of the fallback token file inside the global config directory.
pub const CREDENTIALS_FILE: &str = "credentials.json";

/// The fallback token file, beside the global config it belongs with.
fn default_file_path() -> Result<PathBuf> {
    let dir =
        crate::config::Config::global_config_dir().context("Failed to determine home directory")?;
    Ok(dir.join(CREDENTIALS_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `keyring-core` takes the default store as process-global startup state,
    /// so under `cargo test`, where the whole binary is one process, installing
    /// one per test lets a parallel run swap the store another test is midway
    /// through. (CI runs `cargo nextest`, which gives each test its own.) One
    /// mock either way; every test below keys its entries by a profile name of
    /// its own.
    fn mock_keychain() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            set_default_store(keyring_core::mock::Store::new().unwrap());
        });
    }

    fn fixture_tokens() -> TokenSet {
        TokenSet {
            access_token: SecretString::new("access-abc".into()),
            refresh_token: Some(SecretString::new("refresh-xyz".into())),
            expires_at_unix: 1_900_000_000,
            scopes: vec!["read:jira-work".into(), "offline_access".into()],
            cloud_id: Some("cloud-1".into()),
        }
    }

    #[test]
    fn debug_redacts_secrets() {
        let t = fixture_tokens();
        let dbg = format!("{:?}", t);
        assert!(!dbg.contains("access-abc"));
        assert!(!dbg.contains("refresh-xyz"));
        assert!(dbg.contains("<redacted>"));
    }

    #[test]
    fn roundtrip_via_on_disk() {
        let t = fixture_tokens();
        let on_disk = OnDisk::from(&t);
        let back: TokenSet = on_disk.into();
        assert_eq!(back.access_token.expose_secret(), "access-abc");
        assert_eq!(back.refresh_token.unwrap().expose_secret(), "refresh-xyz");
        assert_eq!(back.expires_at_unix, 1_900_000_000);
        assert_eq!(back.scopes, vec!["read:jira-work", "offline_access"]);
        assert_eq!(back.cloud_id.as_deref(), Some("cloud-1"));
    }

    #[test]
    fn expiry_detection_with_buffer() {
        let now = now_unix();
        let mut t = fixture_tokens();
        t.expires_at_unix = now + 600;
        assert!(!t.is_expired_with_buffer(300));
        t.expires_at_unix = now + 100;
        assert!(t.is_expired_with_buffer(300));
        t.expires_at_unix = now - 1;
        assert!(t.is_expired_with_buffer(0));
    }

    #[test]
    fn seconds_until_expiry_matches_clock() {
        let now = now_unix();
        let mut t = fixture_tokens();
        t.expires_at_unix = now + 500;
        let delta = t.seconds_until_expiry();
        assert!((498..=500).contains(&delta), "got {}", delta);
    }

    #[test]
    fn the_opt_out_value_decides_keychain_access() {
        use KeychainAccess::{Allowed, Forbidden};
        // Truthy → the file store alone
        for set in ["1", "true", "TRUE", "yes"] {
            assert_eq!(KeychainAccess::from_opt_out(Some(set)), Forbidden, "{set}");
        }
        // Falsy / unset → keychain stays on (blank-value policy)
        assert_eq!(KeychainAccess::from_opt_out(None), Allowed);
        for unset in ["", "   ", "0", "false", "False"] {
            assert_eq!(
                KeychainAccess::from_opt_out(Some(unset)),
                Allowed,
                "{unset}"
            );
        }
    }

    #[tokio::test]
    async fn deleting_an_absent_store_does_not_create_files() {
        let dir = tempfile::tempdir().unwrap();
        for path in [
            dir.path().join("credentials.json"),
            dir.path().join("absent").join("credentials.json"),
        ] {
            TokenStore::at("absent", path.clone(), KeychainAccess::Forbidden)
                .delete()
                .await
                .unwrap();
            assert!(!remove_credentials_file(&path).unwrap());
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_redirected_lock_is_refused_without_changing_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let target = dir.path().join("elsewhere");
        fs::write(&path, "{}").unwrap();
        fs::write(&target, "untouched").unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("credentials.json.lock")).unwrap();
        let store = TokenStore::at("default", path.clone(), KeychainAccess::Forbidden);
        let json = serde_json::to_string(&OnDisk::from(&fixture_tokens())).unwrap();
        assert!(store.file_save(&json).is_err());
        assert!(store.file_delete().is_err());
        assert!(remove_credentials_file(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        assert_eq!(fs::read_to_string(&target).unwrap(), "untouched");
    }

    #[test]
    fn file_save_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let store = TokenStore::at("default", path.clone(), KeychainAccess::Allowed);

        let on_disk = OnDisk::from(&fixture_tokens());
        let json = serde_json::to_string(&on_disk).unwrap();
        store.file_save(&json).unwrap();

        let loaded = store.file_load().unwrap().unwrap();
        assert_eq!(loaded.access_token.expose_secret(), "access-abc");
        assert_eq!(loaded.cloud_id.as_deref(), Some("cloud-1"));
        assert!(path.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn file_delete_clears_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let store = TokenStore::at("default", path.clone(), KeychainAccess::Allowed);

        let json = serde_json::to_string(&OnDisk::from(&fixture_tokens())).unwrap();
        store.file_save(&json).unwrap();
        assert!(store.file_load().unwrap().is_some());

        store.file_delete().unwrap();
        assert!(store.file_load().unwrap().is_none());
        assert!(!path.exists());
    }

    /// A keychain that would not answer has not reported an absence. Reading
    /// it as one is what turns a locked keychain into "no session stored — run
    /// `auth login`", which replaces the session instead of reaching it.
    #[tokio::test]
    async fn a_refusing_keychain_is_not_an_absent_session() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let store = TokenStore::at("locked-read", path, KeychainAccess::Allowed);

        let entry = Entry::new(KEYRING_SERVICE, "locked-read").unwrap();
        entry.set_password("{}").unwrap();
        entry
            .as_any()
            .downcast_ref::<keyring_core::mock::Cred>()
            .expect("the mock store hands out mock credentials")
            .set_error(KeyringError::NoStorageAccess(Box::new(
                std::io::Error::other("the keychain is locked"),
            )));

        let err = store.load().await.unwrap_err().to_string();

        assert!(err.contains("would not answer"), "{err}");
        assert!(err.contains("locked-read"), "{err}");
        assert!(err.contains("locked"), "{err}");
    }

    /// The same reading on the way in: a link whose target is away answers
    /// `NotFound` about the target, and calling that an empty store reports no
    /// session for one that comes back with the volume.
    #[cfg(unix)]
    #[tokio::test]
    async fn loading_through_a_link_whose_target_is_away_is_not_an_empty_store() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("credentials.json");
        std::os::unix::fs::symlink(dir.path().join("unmounted.json"), &link).unwrap();

        let err = TokenStore::at("away-read", link, KeychainAccess::Allowed)
            .load()
            .await
            .unwrap_err()
            .to_string();

        assert!(err.contains("Failed to read credentials file"), "{err}");
    }

    /// The mirror of the test below: a file half that refuses must not take the
    /// keychain down with it either. Whichever one fails, the other is still
    /// holding a token.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_refusing_file_store_still_leaves_the_keychain_cleared() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("credentials.json");
        std::os::unix::fs::symlink(dir.path().join("elsewhere.json"), &link).unwrap();
        let store = TokenStore::at("refusing-file", link, KeychainAccess::Allowed);

        Entry::new(KEYRING_SERVICE, "refusing-file")
            .unwrap()
            .set_password("{}")
            .unwrap();

        let err = store.delete().await.unwrap_err().to_string();

        assert!(err.contains("not a regular file"), "{err}");
        assert!(
            matches!(
                Entry::new(KEYRING_SERVICE, "refusing-file")
                    .unwrap()
                    .get_password(),
                Err(KeyringError::NoEntry)
            ),
            "the keychain token survived a refused file delete"
        );
    }

    /// A keychain that refuses must not take the file store down with it: the
    /// machines that keep tokens in the file are exactly the ones where the
    /// keychain is unreachable, and a logout there was leaving the token behind.
    #[tokio::test]
    async fn a_refusing_keychain_still_leaves_the_file_cleared() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let store = TokenStore::at("refusing-keychain", path.clone(), KeychainAccess::Allowed);

        store
            .file_save(&serde_json::to_string(&OnDisk::from(&fixture_tokens())).unwrap())
            .unwrap();
        assert!(path.exists());

        let entry = Entry::new(KEYRING_SERVICE, "refusing-keychain").unwrap();
        entry
            .as_any()
            .downcast_ref::<keyring_core::mock::Cred>()
            .expect("the mock store hands out mock credentials")
            .set_error(KeyringError::NoStorageAccess(Box::new(
                std::io::Error::other("the keychain is locked"),
            )));

        let err = store.delete().await.unwrap_err().to_string();
        assert!(err.contains("Failed to clear the keychain entry"), "{err}");
        assert!(
            !path.exists(),
            "the file token survived a failed keychain delete"
        );
    }

    /// The whole of what the opt-out promises, held against a keychain that
    /// does hold this profile's session: it is neither read nor cleared, and
    /// the file store answers alone. Both halves are the documented reason the
    /// flag is a per-environment setting rather than a per-call toggle, and
    /// each is the shape of a real session — one resurrected by unsetting the
    /// flag, one left behind by a logout under it.
    #[tokio::test]
    async fn a_store_forbidden_the_keychain_neither_reads_nor_clears_what_it_holds() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let machine = TokenStore::at("opted-out", path.clone(), KeychainAccess::Allowed);
        let opted_out = TokenStore::at("opted-out", path.clone(), KeychainAccess::Forbidden);

        assert_eq!(
            machine.save(&fixture_tokens()).await.unwrap(),
            TokenStorageBackend::Keyring
        );

        // Read: the keychain holds the session and this store does not reach it.
        assert!(opted_out.load().await.unwrap().is_none());
        // Write: it lands in the file, and the keychain still holds the older one.
        assert_eq!(
            opted_out.save(&fixture_tokens()).await.unwrap(),
            TokenStorageBackend::File
        );
        // Clear: success, and the entry the flag forbade touching is still there.
        opted_out.delete().await.unwrap();
        assert_eq!(
            machine.load().await.unwrap().unwrap().backend,
            TokenStorageBackend::Keyring
        );

        // And an enumeration says it did not happen rather than reporting the
        // file's profiles as the whole of what is stored.
        let stored = stored_profiles(Some(&path), KeychainAccess::Forbidden).await;
        assert_eq!(stored.keyring, KeyringEnumeration::Skipped);
    }

    /// The Windows spec interpolates the service name into a regex, so the name
    /// has to mean itself there. A gate rather than a note: the spec is
    /// compiled out on every other target, and a metacharacter would silently
    /// widen what an uninstall thinks it has to clear.
    #[test]
    fn the_service_name_carries_no_regex_meaning() {
        assert!(
            KEYRING_SERVICE
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "{KEYRING_SERVICE} would not be a literal in the Windows search pattern"
        );
    }

    /// A store searches by its own spelling, so what comes back can be wider
    /// than what was asked for. The service each entry names is what decides.
    #[tokio::test]
    async fn an_entry_belonging_to_another_service_is_not_one_of_these_profiles() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");

        TokenStore::at("ours", path.clone(), KeychainAccess::Allowed)
            .save(&fixture_tokens())
            .await
            .unwrap();
        Entry::new(&format!("{KEYRING_SERVICE}-extra"), "theirs")
            .unwrap()
            .set_password("x")
            .unwrap();

        let stored = stored_profiles(Some(&path), KeychainAccess::Allowed).await;
        assert_eq!(stored.keyring, KeyringEnumeration::Listed);
        assert!(stored.profiles.contains("ours"), "{:?}", stored.profiles);
        assert!(!stored.profiles.contains("theirs"), "{:?}", stored.profiles);
    }

    /// A file that will not parse still holds whatever is in it. Reporting no
    /// profiles is the answer that makes an uninstall believe there is nothing
    /// left to name.
    #[tokio::test]
    async fn a_credentials_file_that_cannot_be_read_says_so() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        fs::write(&path, "{ not json").unwrap();

        let stored = stored_profiles(Some(&path), KeychainAccess::Allowed).await;
        assert!(
            stored
                .file_error
                .is_some_and(|reason| reason.contains("credentials")),
            "an unreadable file passed for an empty one"
        );
    }

    /// A file that cannot be opened is not a file with nothing in it. Reading
    /// the failure as an empty answer is what lets an uninstall report every
    /// profile cleared without having read one.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_credentials_file_that_cannot_be_opened_says_so() {
        crate::test_support::require_enforced_modes();
        use std::os::unix::fs::PermissionsExt;
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let closed = dir.path().join("closed");
        fs::create_dir(&closed).unwrap();
        let path = closed.join("credentials.json");
        fs::write(&path, "{}").unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();

        let stored = stored_profiles(Some(&path), KeychainAccess::Allowed).await;
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();

        assert!(
            stored.file_error.is_some(),
            "a file that would not open passed for an empty one"
        );
    }

    /// The rewrite is a rename, so through a link it replaces the link and
    /// leaves the tokens at the far end. Saving and clearing hold the file to
    /// the same shape; guarding only one of them is how a login came to
    /// silently take the redirect a logout refused to follow.
    #[cfg(unix)]
    #[tokio::test]
    async fn saving_through_a_link_is_refused_as_clearing_through_one_is() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("elsewhere.json");
        let link = dir.path().join("credentials.json");
        fs::write(&real, "{}").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let err = TokenStore::at("linked-save", link.clone(), KeychainAccess::Allowed)
            .file_save("{}")
            .unwrap_err()
            .to_string();

        assert!(err.contains("not a regular file"), "{err}");
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    /// The write rewrites the whole map, so reading it as empty when it will
    /// not parse replaces every other profile's tokens with this one's.
    #[test]
    fn saving_beside_a_file_that_will_not_parse_takes_nothing_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        fs::write(&path, "{ not json").unwrap();

        let token = serde_json::to_string(&OnDisk::from(&fixture_tokens())).unwrap();

        let err = TokenStore::at("newcomer", path.clone(), KeychainAccess::Allowed)
            .file_save(&token)
            .unwrap_err();

        assert!(
            format!("{err:#}").contains("remove it to start over"),
            "{err:#}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    }

    /// A link whose target is away reads as an empty file, so the profile
    /// stored behind it is "not there", nothing happens, and the call reports
    /// a cleared session. The target comes back holding the token.
    #[cfg(unix)]
    #[tokio::test]
    async fn clearing_through_a_link_whose_target_is_away_is_refused() {
        mock_keychain();
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("credentials.json");
        std::os::unix::fs::symlink(dir.path().join("unmounted.json"), &link).unwrap();

        let err = TokenStore::at("away", link.clone(), KeychainAccess::Allowed)
            .delete()
            .await
            .unwrap_err()
            .to_string();

        assert!(err.contains("not a regular file"), "{err}");
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    /// Unlinking a symlink removes the link. The tokens stay readable where it
    /// pointed, which is the one thing a cleared session must not mean.
    #[cfg(unix)]
    #[test]
    fn a_credentials_path_that_is_a_link_is_refused_rather_than_unlinked() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("elsewhere.json");
        let link = dir.path().join("credentials.json");
        fs::write(&real, "{}").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let err = remove_credentials_file(&link).unwrap_err().to_string();
        assert!(err.contains("not a regular file"), "{err}");
        assert!(link.exists() && real.is_file());
        assert!(!remove_credentials_file(&dir.path().join("absent.json")).unwrap());
    }

    /// End-to-end exercise of the keyring path via `keyring_core::mock`.
    /// Pre-installing the mock also verifies that `ensure_store_installed`
    /// honors a store already configured by an embedder/test.
    #[tokio::test]
    async fn keyring_path_roundtrip_via_mock() {
        mock_keychain();

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let store = TokenStore::at("keyring-roundtrip", path, KeychainAccess::Allowed);

        let backend = store.save(&fixture_tokens()).await.unwrap();
        assert_eq!(backend, TokenStorageBackend::Keyring);

        let loaded = store
            .load()
            .await
            .unwrap()
            .expect("tokens must be present after save");
        assert_eq!(loaded.backend, TokenStorageBackend::Keyring);
        assert_eq!(loaded.tokens.access_token.expose_secret(), "access-abc");
        assert_eq!(loaded.tokens.cloud_id.as_deref(), Some("cloud-1"));

        store.delete().await.unwrap();
        assert!(store.load().await.unwrap().is_none());
    }

    #[test]
    fn file_multi_profile_isolation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("credentials.json");
        let s1 = TokenStore::at("default", path.clone(), KeychainAccess::Allowed);
        let s2 = TokenStore::at("work", path.clone(), KeychainAccess::Allowed);

        let t1 = fixture_tokens();
        let mut t2 = fixture_tokens();
        t2.cloud_id = Some("cloud-work".into());

        s1.file_save(&serde_json::to_string(&OnDisk::from(&t1)).unwrap())
            .unwrap();
        s2.file_save(&serde_json::to_string(&OnDisk::from(&t2)).unwrap())
            .unwrap();

        assert_eq!(
            s1.file_load().unwrap().unwrap().cloud_id.as_deref(),
            Some("cloud-1")
        );
        assert_eq!(
            s2.file_load().unwrap().unwrap().cloud_id.as_deref(),
            Some("cloud-work")
        );

        s1.file_delete().unwrap();
        assert!(s1.file_load().unwrap().is_none());
        assert!(
            s2.file_load().unwrap().is_some(),
            "work profile must survive default delete"
        );
    }
}
