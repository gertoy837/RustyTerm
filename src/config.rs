use anyhow::{Context, Result};
use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use uuid::Uuid;

const SERVICE_NAME: &str = "rustyterm";

/// Serializes concurrent reads/writes to `known_hosts` across SSH worker tasks.
static KNOWN_HOSTS_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthMethod {
    Password,
    PrivateKey { key_path: String },
}

impl Default for AuthMethod {
    fn default() -> Self {
        Self::Password
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostProfile {
    pub id: String,
    pub name: String,
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    #[serde(default)]
    pub auth: AuthMethod,
    #[serde(default)]
    pub jump_host_id: Option<String>,
    #[serde(default)]
    pub workspace: Option<String>,
}

fn default_port() -> u16 {
    22
}

impl HostProfile {
    pub fn new(
        name: String,
        host: String,
        port: u16,
        username: String,
        auth: AuthMethod,
        jump_host_id: Option<String>,
        workspace: Option<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            host,
            port,
            username,
            auth,
            jump_host_id,
            workspace,
        }
    }

    pub fn keyring_account(&self) -> String {
        format!("profile:{}", self.id)
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct HostsConfig {
    #[serde(default)]
    pub workspaces: Vec<String>,
    #[serde(default)]
    pub profiles: Vec<HostProfile>,
}

fn default_theme_preset() -> String {
    "soft_dark".to_string()
}

fn default_terminal_font_size() -> f32 {
    14.0
}

fn default_cursor_style() -> String {
    "block".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_theme_preset")]
    pub theme_preset: String,
    #[serde(default)]
    pub accent_hex: Option<String>,
    #[serde(default = "default_terminal_font_size")]
    pub terminal_font_size: f32,
    #[serde(default = "default_cursor_style")]
    pub cursor_style: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_preset: default_theme_preset(),
            accent_hex: None,
            terminal_font_size: default_terminal_font_size(),
            cursor_style: default_cursor_style(),
        }
    }
}

/// Returns `%APPDATA%\rustyterm` on Windows (or platform config dir fallback).
pub fn config_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("rustyterm");
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return PathBuf::from(home).join(".config").join("rustyterm");
    }
    PathBuf::from(".")
}

/// Returns `%APPDATA%\rustyterm\hosts.toml` on Windows.
pub fn config_file_path() -> PathBuf {
    config_dir().join("hosts.toml")
}

/// Returns `%APPDATA%\rustyterm\settings.toml` on Windows.
pub fn settings_file_path() -> PathBuf {
    config_dir().join("settings.toml")
}

pub fn load_settings() -> AppSettings {
    let path = settings_file_path();
    let Ok(content) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    let mut parsed: AppSettings = toml::from_str(&content).unwrap_or_default();
    parsed.terminal_font_size = parsed.terminal_font_size.clamp(11.0, 26.0);
    if !matches!(
        parsed.cursor_style.as_str(),
        "block" | "bar" | "underline"
    ) {
        parsed.cursor_style = default_cursor_style();
    }
    parsed
}

/// Atomically writes `content` to `path` via a sibling temporary file so crashes
/// or power loss never leave a truncated/corrupted config file.
fn atomic_write(path: &std::path::Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create config dir {}", parent.display()))?;
    }
    let tmp_name = format!(
        "{}.{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config"),
        Uuid::new_v4()
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        let mut f = fs::File::create(&tmp_path)
            .with_context(|| format!("Failed to create temp file {}", tmp_path.display()))?;
        f.write_all(content.as_bytes())
            .with_context(|| format!("Failed to write temp file {}", tmp_path.display()))?;
        let _ = f.sync_all();
    }
    if fs::rename(&tmp_path, path).is_err() {
        // On Windows `fs::rename` can fail if target exists; remove-then-rename fallback
        let _ = fs::remove_file(path);
        fs::rename(&tmp_path, path).with_context(|| {
            format!(
                "Failed to replace {} with {}",
                path.display(),
                tmp_path.display()
            )
        })?;
    }
    Ok(())
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let path = settings_file_path();
    let serialized = toml::to_string_pretty(settings).context("Failed to serialize settings")?;
    atomic_write(&path, &serialized)
        .with_context(|| format!("Failed to write settings to {}", path.display()))
}

/// Returns `%APPDATA%\rustyterm\known_hosts` on Windows.
pub fn known_hosts_file_path() -> PathBuf {
    config_dir().join("known_hosts")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHostEntry {
    pub host_port: String,
    pub key_type: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnownHostStatus {
    Trusted,
    Unknown,
    Mismatch { expected_fingerprint: String },
}

/// Parses known_hosts file content into structured entries.
fn parse_known_hosts_str(content: &str) -> Vec<KnownHostEntry> {
    let mut entries = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(host_port), Some(key_type), Some(fingerprint)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        entries.push(KnownHostEntry {
            host_port: host_port.to_string(),
            key_type: key_type.to_string(),
            fingerprint: fingerprint.to_string(),
        });
    }
    entries
}

/// Checks a host key against in-memory `known_hosts` content.
fn check_known_host_in_str(
    content: &str,
    host_port: &str,
    key_type: &str,
    fingerprint: &str,
) -> KnownHostStatus {
    let mut mismatched: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(stored_host) = parts.next() else {
            continue;
        };
        let Some(stored_key_type) = parts.next() else {
            continue;
        };
        let Some(stored_fp) = parts.next() else {
            continue;
        };

        if stored_host.eq_ignore_ascii_case(host_port) {
            if stored_key_type == key_type && stored_fp == fingerprint {
                return KnownHostStatus::Trusted;
            }
            if stored_key_type == key_type || mismatched.is_none() {
                mismatched = Some(stored_fp.to_string());
            }
        }
    }

    if let Some(expected_fingerprint) = mismatched {
        KnownHostStatus::Mismatch {
            expected_fingerprint,
        }
    } else {
        KnownHostStatus::Unknown
    }
}

/// Loads all stored host fingerprints from `%APPDATA%\rustyterm\known_hosts`.
pub fn load_known_hosts() -> Result<Vec<KnownHostEntry>> {
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = known_hosts_file_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read known_hosts from {}", path.display()))?;
    Ok(parse_known_hosts_str(&content))
}

/// Removes a specific known host entry from `%APPDATA%\rustyterm\known_hosts`.
pub fn remove_known_host(host_port: &str, key_type: &str, fingerprint: &str) -> Result<()> {
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = known_hosts_file_path();
    if !path.exists() {
        return Ok(());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read known_hosts from {}", path.display()))?;

    let mut kept_lines = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            kept_lines.push(line.to_string());
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let matches_target = match (parts.next(), parts.next(), parts.next()) {
            (Some(h), Some(kt), Some(fp)) => {
                h.eq_ignore_ascii_case(host_port) && kt == key_type && fp == fingerprint
            }
            _ => false,
        };
        if !matches_target {
            kept_lines.push(line.to_string());
        }
    }

    let mut output = kept_lines.join("\n");
    if !output.is_empty() {
        output.push('\n');
    }
    atomic_write(&path, &output)
        .with_context(|| format!("Failed to update known_hosts at {}", path.display()))?;
    Ok(())
}

/// Imports non-hashed OpenSSH entries from `%USERPROFILE%\.ssh\known_hosts` into RustyTerm's `known_hosts`.
pub fn import_openssh_known_hosts() -> Result<usize> {
    let ssh_path = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join(".ssh").join("known_hosts"))
        .ok_or_else(|| anyhow::anyhow!("Could not locate user home directory"))?;

    if !ssh_path.exists() {
        return Err(anyhow::anyhow!(
            "File not found: {}",
            ssh_path.display()
        ));
    }

    let content = fs::read_to_string(&ssh_path)
        .with_context(|| format!("Failed to read {}", ssh_path.display()))?;
    let mut existing = load_known_hosts().unwrap_or_default();
    let mut imported = 0usize;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('@') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(hosts_csv), Some(key_type), Some(key_b64)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };

        let Ok(pub_key) = russh::keys::PublicKey::from_openssh(&format!("{key_type} {key_b64}"))
        else {
            continue;
        };
        let fp = pub_key
            .fingerprint(russh::keys::HashAlg::Sha256)
            .to_string();

        for raw_host in hosts_csv.split(',') {
            let h = raw_host.trim();
            if h.is_empty() || h.starts_with('|') || h.contains('*') || h.contains('?') {
                continue;
            }
            let host_port = if let Some(rest) = h.strip_prefix('[') {
                if let Some((host, port)) = rest.split_once("]:") {
                    format!("{host}:{port}")
                } else {
                    continue;
                }
            } else {
                format!("{h}:22")
            };

            let already_exists = existing.iter().any(|e| {
                e.host_port.eq_ignore_ascii_case(&host_port)
                    && e.key_type == key_type
                    && e.fingerprint == fp
            });
            if !already_exists {
                save_known_host(&host_port, key_type, &fp)?;
                existing.push(KnownHostEntry {
                    host_port,
                    key_type: key_type.to_string(),
                    fingerprint: fp.clone(),
                });
                imported += 1;
            }
        }
    }

    Ok(imported)
}

/// Checks `%APPDATA%\rustyterm\known_hosts` for `host:port key_type sha256_fingerprint`.
pub fn check_known_host(host_port: &str, key_type: &str, fingerprint: &str) -> KnownHostStatus {
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = known_hosts_file_path();
    let Ok(content) = fs::read_to_string(&path) else {
        return KnownHostStatus::Unknown;
    };
    check_known_host_in_str(&content, host_port, key_type, fingerprint)
}

/// Appends a newly trusted host fingerprint to `%APPDATA%\rustyterm\known_hosts`.
pub fn save_known_host(host_port: &str, key_type: &str, fingerprint: &str) -> Result<()> {
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = known_hosts_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create config dir {}", parent.display()))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("Failed to open {}", path.display()))?;
    writeln!(file, "{host_port} {key_type} {fingerprint}")
        .with_context(|| format!("Failed to write known host to {}", path.display()))?;
    Ok(())
}

pub fn load_hosts_config() -> Result<HostsConfig> {
    let path = config_file_path();
    if !path.exists() {
        return Ok(HostsConfig::default());
    }
    let content = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read profiles from {}", path.display()))?;
    let mut parsed: HostsConfig = toml::from_str(&content)
        .with_context(|| format!("Failed to parse TOML from {}", path.display()))?;

    // Normalize: ensure any workspace referenced by a profile exists in `workspaces`
    for p in &mut parsed.profiles {
        if let Some(ws) = &p.workspace {
            let trimmed = ws.trim().to_string();
            if trimmed.is_empty() {
                p.workspace = None;
            } else {
                if !parsed
                    .workspaces
                    .iter()
                    .any(|w| w.eq_ignore_ascii_case(&trimmed))
                {
                    parsed.workspaces.push(trimmed.clone());
                }
                p.workspace = Some(trimmed);
            }
        }
    }

    Ok(parsed)
}

pub fn save_hosts_config(cfg: &HostsConfig) -> Result<()> {
    let path = config_file_path();
    let serialized = toml::to_string_pretty(cfg).context("Failed to serialize hosts config")?;
    atomic_write(&path, &serialized)
        .with_context(|| format!("Failed to write profiles to {}", path.display()))
}

/// Save a password or key passphrase in Windows Credential Manager under service `"rustyterm"`.
pub fn save_secret(account: &str, secret: &str) -> Result<()> {
    let entry = Entry::new(SERVICE_NAME, account)
        .context("Failed to initialize Windows Credential Manager entry")?;
    if secret.is_empty() {
        let _ = entry.delete_credential();
        return Ok(());
    }
    entry
        .set_password(secret)
        .context("Failed to store credential in Windows Credential Manager")?;
    Ok(())
}

/// Load a password or key passphrase from Windows Credential Manager.
pub fn load_secret(account: &str) -> Option<String> {
    let entry = Entry::new(SERVICE_NAME, account).ok()?;
    entry.get_password().ok()
}

/// Remove a stored credential from Windows Credential Manager.
pub fn delete_secret(account: &str) {
    if let Ok(entry) = Entry::new(SERVICE_NAME, account) {
        let _ = entry.delete_credential();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_hosts_check_trusted_unknown_and_mismatch() {
        let sample = "\
# comment line
server1.example.com:22 ssh-ed25519 SHA256:aaaa1111
10.0.0.5:2222 ssh-rsa SHA256:bbbb2222
";
        assert_eq!(
            check_known_host_in_str(sample, "SERVER1.example.com:22", "ssh-ed25519", "SHA256:aaaa1111"),
            KnownHostStatus::Trusted
        );
        assert_eq!(
            check_known_host_in_str(sample, "server2.example.com:22", "ssh-ed25519", "SHA256:cccc3333"),
            KnownHostStatus::Unknown
        );
        assert_eq!(
            check_known_host_in_str(sample, "server1.example.com:22", "ssh-ed25519", "SHA256:evil9999"),
            KnownHostStatus::Mismatch {
                expected_fingerprint: "SHA256:aaaa1111".to_string(),
            }
        );

        let entries = parse_known_hosts_str(sample);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].host_port, "server1.example.com:22");
        assert_eq!(entries[1].key_type, "ssh-rsa");
    }

    #[test]
    fn hosts_config_backward_compatible_toml() {
        let legacy_toml = r#"
[[profiles]]
id = "abc-123"
name = "Legacy Server"
host = "192.168.1.10"
username = "root"
"#;
        let parsed: HostsConfig = toml::from_str(legacy_toml).expect("valid legacy TOML");
        assert_eq!(parsed.profiles.len(), 1);
        assert_eq!(parsed.profiles[0].port, 22);
        assert_eq!(parsed.profiles[0].auth, AuthMethod::Password);
        assert!(parsed.profiles[0].jump_host_id.is_none());
        assert!(parsed.profiles[0].workspace.is_none());
        assert!(parsed.workspaces.is_empty());
    }
}
