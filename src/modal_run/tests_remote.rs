use std::ffi::OsString;
use std::path::Path;

use serde_json::json;

use super::backend_setup::setup_for;
use super::backends::{PI_ENTRY, local_pi_version, parse_version_token};
use super::remote::{FINISH_SCRIPT, RemotePaths, SETUP_SCRIPT};
use super::sweep::{TAG_HOST, TAG_PID, host_name, run_tags, stale_ids};
use super::{reject_unsupported, remote_args};

#[test]
fn remote_paths_mirror_local_paths() {
    let p = RemotePaths::new(Path::new("/home/alice/proj"), Path::new("/home/alice"));
    assert_eq!(p.work_dir, "/home/alice/proj");
    assert!(p.logs_dir.starts_with("/home/alice/.malvinconf/logs/"));
    assert!(
        p.logs_dir
            .ends_with(&crate::workspace_logs_hash(Path::new("/home/alice/proj")))
    );
    let local = crate::malvin_logs_root(Path::new("/home/alice/proj"));
    let local_rel = local
        .strip_prefix(crate::malvin_user_home_root())
        .expect("local logs root under malvin home");
    assert!(Path::new(&p.logs_dir).ends_with(local_rel));
    assert_eq!(p.config_path(), "/home/alice/.malvinconf/config.toml");
    assert_eq!(p.script_env()["MALVIN_MODAL_WORK"], "/home/alice/proj");
    let env = p.malvin_env([("K".to_string(), "v".to_string())].into());
    assert_eq!(
        (env["HOME"].as_str(), env["K"].as_str()),
        ("/home/alice", "v")
    );
    assert!(SETUP_SCRIPT.contains("git rev-parse HEAD") && FINISH_SCRIPT.contains("--binary"));
}

#[test]
fn stale_ids_picks_dead_runs_on_this_host() {
    let listed = json!({ "sandboxes": [
        { "sandbox_id": "dead", "tags": { TAG_HOST: "h", TAG_PID: "1" } },
        { "sandbox_id": "live", "tags": { TAG_HOST: "h", TAG_PID: "2" } },
        { "sandbox_id": "other", "tags": { TAG_HOST: "x", TAG_PID: "1" } },
        { "sandbox_id": "nopid", "tags": { TAG_HOST: "h" } },
    ]});
    assert_eq!(
        stale_ids(&listed, "h", |pid| pid == 2),
        vec!["dead", "nopid"]
    );
    assert!(stale_ids(&json!({}), "h", |_| false).is_empty());
    assert_eq!(run_tags("r", "h", 7)[TAG_PID], "7");
    assert!(!host_name().is_empty());
}

#[test]
fn remote_args_drop_program_and_modal_flag() {
    let raw: Vec<OsString> = ["malvin", "--remote=modal:sandbox", "--quiet", "x"]
        .map(OsString::from)
        .to_vec();
    assert_eq!(
        remote_args(&raw),
        vec![OsString::from("--quiet"), OsString::from("x")]
    );
    assert!(
        reject_unsupported(&["-g", "--ml=inf"])
            .unwrap_err()
            .contains("`--ml=inf`")
    );
    assert!(reject_unsupported(&["-g"]).is_ok());
}

#[test]
fn backend_layers_install_the_cli_each_model_needs() {
    let tmp = tempfile::tempdir().unwrap();
    let pkg = tmp
        .path()
        .join(".malvinconf/sdk-bridges/node_modules/@earendil-works/pi-coding-agent");
    std::fs::create_dir_all(&pkg).unwrap();
    std::fs::write(pkg.join("package.json"), r#"{"version":"1.2.3"}"#).unwrap();
    assert_eq!(local_pi_version(tmp.path()), "1.2.3");
    assert_eq!(local_pi_version(&tmp.path().join("none")), "latest");
    let pi = setup_for("pi:openai/x")
        .unwrap()
        .image_layer(tmp.path())
        .unwrap();
    assert!(
        pi[0].ends_with("@earendil-works/pi-coding-agent@1.2.3"),
        "{pi:?}"
    );
    assert!(
        setup_for("codex:gpt")
            .unwrap()
            .image_layer(tmp.path())
            .unwrap()[0]
            .contains("@openai/codex@")
    );
    assert!(
        setup_for("cursor:auto")
            .unwrap()
            .image_layer(tmp.path())
            .is_none()
    );
    assert_eq!(
        setup_for("pi:openai/x").unwrap().sandbox_env()["MALVIN_PI"],
        PI_ENTRY
    );
    assert!(setup_for("cursor:auto").unwrap().sandbox_env().is_empty());
    assert_eq!(
        setup_for("claude:opus").unwrap().sandbox_env()["IS_SANDBOX"],
        "1"
    );
    assert_eq!(
        parse_version_token("codex-cli 0.155.0\n").as_deref(),
        Some("0.155.0")
    );
    assert_eq!(parse_version_token("v1.2").as_deref(), Some("1.2"));
    assert_eq!(parse_version_token("nope"), None);
    assert_eq!(parse_version_token("glibc 2.31\n").as_deref(), Some("2.31"));
}

#[test]
fn non_git_upload_over_the_cap_is_refused_and_git_trees_are_not_measured() {
    use super::workspace::check_upload_size;
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    std::fs::create_dir_all(d.join("sub")).unwrap();
    std::fs::write(d.join("sub/data"), vec![0u8; 3000]).unwrap();
    std::fs::create_dir_all(d.join("target")).unwrap();
    std::fs::write(d.join("target/big"), vec![0u8; 50_000]).unwrap();
    assert!(check_upload_size(d, 10_000).is_ok());
    let err = check_upload_size(d, 2000).unwrap_err();
    assert!(
        err.contains("not in a git work tree") && err.contains("smaller directory"),
        "{err}"
    );
    crate::test_support::test_utils::git_init(d);
    assert!(check_upload_size(d, 2000).is_ok());
}

#[test]
fn model_lists_prepare_each_backend_once_and_copy_all_login_files() {
    use super::backend_setup::{login_files_for, setups_for};
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join(".codex")).unwrap();
    let auth = tmp.path().join(".codex/auth.json");
    std::fs::write(&auth, "{}").unwrap();
    let models =
        "cursor:auto,codex:gpt-5.6[thinking=high,service=priority],codex:gpt-5,pi:openai/x";
    assert_eq!(setups_for(models).unwrap().len(), 3);
    let layers: Vec<_> = setups_for(models)
        .unwrap()
        .iter()
        .filter_map(|setup| setup.image_layer(tmp.path()))
        .collect();
    assert_eq!(layers.len(), 2);
    assert!(layers[0][0].contains("@openai/codex@"));
    assert!(layers[1][0].contains("pi-coding-agent@"));
    assert!(login_files_for(models, tmp.path()).unwrap().contains(&auth));
    assert!(setups_for("cursor:auto,").is_err());
}

#[test]
fn agy_models_are_refused_on_modal_with_a_clear_message() {
    let home = tempfile::tempdir().expect("tempdir");
    let setup = setup_for("agy:gemini-4-hydrogen").expect("setup");
    let model = crate::config::model_id::parse_model_id("agy:gemini-4-hydrogen").expect("model");
    let err = setup
        .credential_preflight(&model, home.path())
        .expect_err("agy is local-only");
    assert!(err.contains("does not support agy:"), "{err}");
    assert!(setup.image_layer(home.path()).is_none());
    assert!(setup.sandbox_env().is_empty());
    assert!(setup.login_files(home.path()).is_empty());
}

#[test]
fn custom_credential_dirs_are_copied_and_forwarded_to_the_sandbox() {
    let _g = crate::test_support::test_utils::test_env_lock();
    let home = tempfile::tempdir().unwrap();
    let codex_dir = home.path().join("custom-codex");
    let pi_dir = home.path().join("custom-pi");
    std::fs::create_dir_all(&codex_dir).unwrap();
    std::fs::create_dir_all(&pi_dir).unwrap();
    std::fs::write(codex_dir.join("auth.json"), "{}").unwrap();
    std::fs::write(pi_dir.join("auth.json"), "{}").unwrap();
    let codex_var = codex_dir.display().to_string();
    let pi_var = pi_dir.display().to_string();
    crate::agent_process::with_env("CODEX_HOME", Some(&codex_var), || {
        crate::agent_process::with_env("PI_CODING_AGENT_DIR", Some(&pi_var), || {
            crate::agent_process::with_env("OPENAI_API_KEY", None, || {
                let codex = setup_for("codex:x").unwrap();
                assert_eq!(
                    codex.login_files(home.path()),
                    vec![codex_dir.join("auth.json")]
                );
                assert_eq!(codex.sandbox_env()["CODEX_HOME"], codex_var);
                let model = crate::config::model_id::parse_model_id("codex:x").unwrap();
                assert!(codex.credential_preflight(&model, home.path()).is_ok());
                let pi = setup_for("pi:openai/x").unwrap();
                assert_eq!(pi.login_files(home.path()), vec![pi_dir.join("auth.json")]);
                assert_eq!(pi.sandbox_env()["PI_CODING_AGENT_DIR"], pi_var);
            });
        });
    });
}
