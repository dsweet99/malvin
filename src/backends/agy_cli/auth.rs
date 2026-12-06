use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::agent_process::AuthError;

const AGY_STATE_DIR: [&str; 2] = [".gemini", "antigravity-cli"];
const OAUTH_TOKEN_FILE: &str = "antigravity-oauth-token";
const API_KEY_ENV: &str = "GEMINI_API_KEY";
const ADC_ENV: &str = "AGY_ADC_AUTH";
const KEYRING_SERVICE: &str = "gemini";
const KEYRING_ACCOUNT: &str = "antigravity";
const KEYRING_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

pub fn ensure_agy_authenticated() -> Result<(), AuthError> {
    super::agy_cli::discover::resolve_agy_bin().map_err(AuthError)?;
    let token = agy_oauth_token_path();
    if agy_credentials_present(
        &token,
        &|key| std::env::var(key).ok(),
        agy_keyring_login_present(),
    ) {
        return Ok(());
    }
    Err(AuthError(format!(
        "Antigravity (agy:) backend is not authenticated. Run `agy` once and sign in with Google \
         (OS keyring service `{KEYRING_SERVICE}` account `{KEYRING_ACCOUNT}`, or expected {}), \
         set {ADC_ENV}=true for Application Default Credentials, or set {API_KEY_ENV} with \
         \"modelProvider\": \"gemini\" in ~/.gemini/antigravity-cli/settings.json.",
        token.display()
    )))
}

fn agy_oauth_token_path() -> PathBuf {
    let mut path = crate::workspace::user_home::user_home_dir();
    path.extend(AGY_STATE_DIR);
    path.join(OAUTH_TOKEN_FILE)
}

pub(crate) fn agy_credentials_present(
    token: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    keyring_present: bool,
) -> bool {
    keyring_present || token.is_file() || agy_env_credentials_present(env)
}

fn agy_env_credentials_present(env: &dyn Fn(&str) -> Option<String>) -> bool {
    let set = |key: &str| env(key).is_some_and(|value| !value.trim().is_empty());
    let adc = env(ADC_ENV)
        .is_some_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1"));
    adc || set(API_KEY_ENV)
}

pub(crate) fn agy_keyring_login_present() -> bool {
    #[cfg(target_os = "macos")]
    {
        command_succeeds_quietly(macos_keyring_probe(), KEYRING_PROBE_TIMEOUT)
    }
    #[cfg(target_os = "linux")]
    {
        command_succeeds_quietly(linux_keyring_probe(), KEYRING_PROBE_TIMEOUT)
    }
    #[cfg(windows)]
    {
        windows_credential_present()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
fn macos_keyring_probe() -> Command {
    let mut cmd = Command::new("/usr/bin/security");
    cmd.args([
        "find-generic-password",
        "-s",
        KEYRING_SERVICE,
        "-a",
        KEYRING_ACCOUNT,
    ]);
    cmd
}

#[cfg(target_os = "linux")]
fn linux_keyring_probe() -> Command {
    let mut cmd = Command::new("/usr/bin/secret-tool");
    cmd.args([
        "lookup",
        "service",
        KEYRING_SERVICE,
        "username",
        KEYRING_ACCOUNT,
    ]);
    cmd
}

#[cfg(windows)]
fn windows_credential_present() -> bool {
    let mut cmd = Command::new("cmdkey");
    cmd.arg("/list").stdin(Stdio::null());
    let Ok(output) = crate::command_output_timeout::command_output_with_timeout(
        cmd,
        KEYRING_PROBE_TIMEOUT,
        "cmdkey",
    ) else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let hay = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
    hay.contains(&format!("{KEYRING_SERVICE}:{KEYRING_ACCOUNT}"))
}

fn command_succeeds_quietly(mut cmd: Command, timeout: Duration) -> bool {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    wait_success(&mut child, timeout)
}

fn wait_success(child: &mut std::process::Child, timeout: Duration) -> bool {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{KEYRING_ACCOUNT, KEYRING_SERVICE, agy_credentials_present, agy_keyring_login_present};

    #[test]
    fn credentials_come_from_keyring_token_adc_or_an_api_key() {
        let tmp = tempfile::tempdir().expect("tmp");
        let token = tmp.path().join("antigravity-oauth-token");
        let none = |_: &str| None;
        assert!(!agy_credentials_present(&token, &none, false));
        assert!(agy_credentials_present(&token, &none, true));
        let adc = |key: &str| (key == "AGY_ADC_AUTH").then(|| "TRUE".to_string());
        assert!(agy_credentials_present(&token, &adc, false));
        let adc_off = |key: &str| (key == "AGY_ADC_AUTH").then(|| "0".to_string());
        assert!(!agy_credentials_present(&token, &adc_off, false));
        let key = |key: &str| (key == "GEMINI_API_KEY").then(|| "k".to_string());
        assert!(agy_credentials_present(&token, &key, false));
        let blank = |key: &str| (key == "GEMINI_API_KEY").then(|| "  ".to_string());
        assert!(!agy_credentials_present(&token, &blank, false));
        std::fs::write(&token, "{}").expect("write");
        assert!(agy_credentials_present(&token, &none, false));
    }

    #[test]
    fn keyring_probe_targets_agy_go_keyring_identity() {
        #[cfg(target_os = "macos")]
        {
            let rendered = format!("{:?}", super::macos_keyring_probe());
            assert!(
                rendered.contains("/usr/bin/security")
                    && rendered.contains(KEYRING_SERVICE)
                    && rendered.contains(KEYRING_ACCOUNT),
                "{rendered}"
            );
        }
        #[cfg(target_os = "linux")]
        {
            let rendered = format!("{:?}", super::linux_keyring_probe());
            assert!(
                rendered.contains("/usr/bin/secret-tool")
                    && rendered.contains(KEYRING_SERVICE)
                    && rendered.contains(KEYRING_ACCOUNT),
                "{rendered}"
            );
        }
        #[cfg(windows)]
        {
            let _ = stringify!(super::windows_credential_present);
        }
        let _ = KEYRING_SERVICE;
        let _ = KEYRING_ACCOUNT;
        let _ = agy_keyring_login_present();
    }

    #[test]
    fn keyring_probe_ignores_path_shadowed_security_cli() {
        // Live agy uses native keyring APIs. A PATH-shadowed failing `security` stub must
        // not make malvin report unauthenticated when /usr/bin/security can see the entry.
        #[cfg(target_os = "macos")]
        {
            let _lock = crate::test_support::test_utils::test_env_lock();
            let tmp = tempfile::tempdir().expect("tmp");
            let shadow = tmp.path().join("security");
            std::fs::write(&shadow, "#!/bin/sh\nexit 44\n").expect("shadow");
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&shadow).expect("meta").permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&shadow, perms).expect("chmod");
            let mut shadowed = std::ffi::OsString::from(tmp.path().as_os_str());
            shadowed.push(":");
            if let Some(rest) = std::env::var_os("PATH") {
                shadowed.push(rest);
            }
            let absolute_sees_login = std::process::Command::new("/usr/bin/security")
                .args(["find-generic-password", "-s", KEYRING_SERVICE, "-a", KEYRING_ACCOUNT])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            crate::agent_process::with_env(
                "PATH",
                Some(shadowed.to_str().expect("utf8 path")),
                || {
                    if absolute_sees_login {
                        assert!(
                            agy_keyring_login_present(),
                            "PATH stub must not hide a keyring login /usr/bin/security can see"
                        );
                    }
                    let rendered = format!("{:?}", super::macos_keyring_probe());
                    assert!(
                        rendered.contains("/usr/bin/security"),
                        "probe must not resolve `security` via PATH: {rendered}"
                    );
                },
            );
        }
    }

    #[test]
    fn ensure_accepts_env_api_key_when_agy_resolves() {
        let _lock = crate::test_support::test_utils::test_env_lock();
        crate::agent_process::with_env("GEMINI_API_KEY", Some("test-key"), || {
            if crate::backends::agy_cli::discover::resolve_agy_bin().is_ok() {
                assert!(super::ensure_agy_authenticated().is_ok());
            }
        });
    }
}
