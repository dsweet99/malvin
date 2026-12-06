use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::{VenvBridgePackage, venv_python};

const PAYLOAD: &[(&str, &[u8])] = &[
    ("requirements.txt", b"example-sdk==1.0\n"),
    ("bridge.py", b"print('hi')\n"),
];

const PACKAGE: VenvBridgePackage = VenvBridgePackage {
    dir_name: "venv-test-bridge",
    pip_label: "example SDK",
    payload: PAYLOAD,
};

const FAKE_PYTHON: &str = r#"#!/bin/sh
if [ "$1" = "-m" ] && [ "$2" = "venv" ]; then
  mkdir -p "$3/bin" && cp "$0" "$3/bin/python" && exit 0
fi
if [ "$1" = "-m" ] && [ "$2" = "pip" ]; then
  echo "$*" >> "$(dirname "$0")/../../pip.log"
  exit 0
fi
exit 3
"#;

fn write_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, body).expect("write script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

#[test]
fn install_creates_venv_runs_pip_once_and_reuses_it() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let python = write_script(tmp.path(), "python3", FAKE_PYTHON);
    let dest = tmp.path().join("bridge");
    let resolve = || Ok(python.clone());

    let bridge = PACKAGE.install_into_using(&dest, &resolve).expect("install");
    assert_eq!(bridge.python, venv_python(&dest));
    assert_eq!(bridge.script("bridge.py"), dest.join("bridge.py"));
    assert!(dest.join("bridge.py").is_file());
    assert!(PACKAGE.deps_current(&dest));
    let pip_log = std::fs::read_to_string(dest.join("pip.log")).expect("pip log");
    assert!(pip_log.contains("install"), "{pip_log}");
    assert!(pip_log.contains("requirements.txt"), "{pip_log}");

    let never = || Err::<PathBuf, String>("python must not be needed again".into());
    PACKAGE.install_into_using(&dest, &never).expect("reuse");
    let again = std::fs::read_to_string(dest.join("pip.log")).expect("pip log");
    assert_eq!(again.lines().count(), 1);
}

#[test]
fn failed_venv_creation_reports_the_command_and_leaves_no_stamp() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let python = write_script(tmp.path(), "python3", "#!/bin/sh\nexit 1\n");
    let dest = tmp.path().join("bridge");
    let resolve = || Ok(python.clone());

    let error = PACKAGE
        .install_into_using(&dest, &resolve)
        .expect_err("venv must fail");
    assert!(error.contains("-m venv"), "{error}");
    assert!(error.contains("Python >= 3.10"), "{error}");
    assert!(!PACKAGE.deps_current(&dest));
}

#[test]
fn changed_requirements_invalidate_the_stamp() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let python = write_script(tmp.path(), "python3", FAKE_PYTHON);
    let dest = tmp.path().join("bridge");
    let resolve = || Ok(python.clone());
    PACKAGE.install_into_using(&dest, &resolve).expect("install");

    let newer = VenvBridgePackage {
        payload: &[("requirements.txt", b"example-sdk==2.0\n")],
        ..PACKAGE
    };
    assert!(!newer.deps_current(&dest));
}
