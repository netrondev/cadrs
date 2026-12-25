//! API keys, kept out of `ai.ron`: in the system's keyring where there is one (Keychain,
//! Windows' Credential Manager, the Secret Service on Linux), else in a file only its owner can
//! read, else read from the provider's environment variable ([`ProviderKind::key_env`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::ProviderKind;

/// The keyring's service name for cadrs' AI keys.
const KEYRING_SERVICE: &str = "cadrs-ai";

/// Where a key was found or put.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Keyring,
    File,
    Env,
}

/// The key store.
#[derive(Debug, Clone)]
pub struct Secrets {
    /// The file used when there is no keyring (`ai-keys.ron`, mode 0600).
    file: PathBuf,
    /// Whether to try the system's keyring first (off in tests).
    keyring: bool,
}

impl Secrets {
    /// Keys under `dir` (the app's config folder), with the system keyring tried first.
    pub fn new(dir: &Path) -> Secrets {
        Secrets {
            file: dir.join("ai-keys.ron"),
            keyring: cfg!(not(test)),
        }
    }

    /// A store using only the file (tests, and machines whose keyring misbehaves).
    pub fn file_only(dir: &Path) -> Secrets {
        Secrets {
            file: dir.join("ai-keys.ron"),
            keyring: false,
        }
    }

    /// The key stored under `code` (a [`ProviderKind::code`] or an STT key code), with where
    /// it came from; `env` is the environment variable to try last.
    pub fn get(&self, code: &str, env: Option<&str>) -> Option<(String, KeySource)> {
        if self.keyring
            && let Some(k) = keyring_get(code)
        {
            return Some((k, KeySource::Keyring));
        }
        if let Some(k) = self.read_file().remove(code) {
            return Some((k, KeySource::File));
        }
        let v = std::env::var(env?).ok()?;
        let v = v.trim();
        (!v.is_empty()).then(|| (v.to_string(), KeySource::Env))
    }

    /// A provider's key.
    pub fn provider_key(&self, p: ProviderKind) -> Option<String> {
        self.get(p.code(), p.key_env()).map(|(k, _)| k)
    }

    /// Stores `key` under `code`: in the keyring if it takes it, else in the file. An empty key
    /// removes it.
    pub fn set(&self, code: &str, key: &str) -> Result<KeySource, String> {
        let key = key.trim();
        if key.is_empty() {
            self.remove(code)?;
            return Ok(KeySource::File);
        }
        if self.keyring && keyring_set(code, key) {
            // A copy left in the file from before would be read if the keyring later fails.
            let mut keys = self.read_file();
            if keys.remove(code).is_some() {
                self.write_file(&keys)?;
            }
            return Ok(KeySource::Keyring);
        }
        let mut keys = self.read_file();
        keys.insert(code.to_string(), key.to_string());
        self.write_file(&keys)?;
        Ok(KeySource::File)
    }

    /// Forgets the key under `code` (keyring and file).
    pub fn remove(&self, code: &str) -> Result<(), String> {
        if self.keyring {
            keyring_delete(code);
        }
        let mut keys = self.read_file();
        if keys.remove(code).is_some() {
            self.write_file(&keys)?;
        }
        Ok(())
    }

    fn read_file(&self) -> BTreeMap<String, String> {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| ron::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn write_file(&self, keys: &BTreeMap<String, String>) -> Result<(), String> {
        let text = ron::to_string(keys).map_err(|e| e.to_string())?;
        write_private(&self.file, text.as_bytes()).map_err(|e| e.to_string())
    }
}

/// Writes a file only its owner can read: to a temporary name, then renamed.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)
}

fn keyring_entry(code: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, code).ok()
}

fn keyring_get(code: &str) -> Option<String> {
    keyring_entry(code)?.get_password().ok()
}

fn keyring_set(code: &str, key: &str) -> bool {
    keyring_entry(code).is_some_and(|e| e.set_password(key).is_ok())
}

fn keyring_delete(code: &str) {
    if let Some(e) = keyring_entry(code) {
        let _ = e.delete_credential();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("cadrs-ai-secrets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_key_is_kept_in_a_private_file_and_can_be_removed() {
        let d = dir("file");
        let s = Secrets::file_only(&d);
        assert_eq!(s.get("anthropic", None), None);
        assert_eq!(s.set("anthropic", " sk-test ").unwrap(), KeySource::File);
        assert_eq!(
            s.get("anthropic", None),
            Some(("sk-test".into(), KeySource::File))
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(d.join("ai-keys.ron"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        s.set("anthropic", "").unwrap();
        assert_eq!(s.get("anthropic", None), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_environment_is_read_last() {
        let d = dir("env");
        let s = Secrets::file_only(&d);
        let var = "CADRS_AI_TEST_KEY_ENV";
        // SAFETY: this test alone uses this variable.
        unsafe { std::env::set_var(var, "from-env") };
        assert_eq!(
            s.get("x", Some(var)),
            Some(("from-env".into(), KeySource::Env))
        );
        s.set("x", "from-file").unwrap();
        assert_eq!(s.get("x", Some(var)).unwrap().1, KeySource::File);
        unsafe { std::env::remove_var(var) };
        let _ = std::fs::remove_dir_all(&d);
    }
}
