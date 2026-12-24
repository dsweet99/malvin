use std::path::Path;
use std::process::Command;

use super::{ModalBridge, ModalInvocation, Prepared, upload_all};
use crate::modal_run::config::parse_modal_config;
use crate::modal_run::image::image_spec;
use crate::modal_run::options::ModalOptions;
use crate::modal_run::remote::RemotePaths;
use crate::modal_run::session_state::Plan;

const RECORDING_BRIDGE: &str = r#"i=0
while read -r l; do
  i=$((i+1)); printf '%s\n' "$l" >> "$0"; echo "{\"id\":$i,\"ok\":true}"
done"#;

fn prepared(root: &Path) -> Prepared {
    let cfg_root = crate::config::config_toml::parse_toml_document("").unwrap();
    let cfg = parse_modal_config(&cfg_root, 4).unwrap();
    let spec = image_spec(&cfg, "grok:auto", None).unwrap();
    Prepared {
        staging: tempfile::tempdir().unwrap(),
        cwd: root.to_path_buf(),
        home: root.to_path_buf(),
        logs_root: root.join("logs"),
        paths: RemotePaths::new(root, root),
        has_logs: false,
        plan: Plan {
            cfg,
            cfg_root,
            spec,
        },
    }
}

fn recorded_uploads(root: &Path, record: &str) -> String {
    let record = root.join(record);
    let mut cmd = Command::new("sh");
    cmd.args(["-c", RECORDING_BRIDGE]).arg(&record);
    let mut bridge = ModalBridge::spawn(cmd).unwrap();
    let inv = ModalInvocation {
        remote_args: Vec::new(),
        model: "grok:auto".to_string(),
        request_files: Vec::new(),
        options: ModalOptions::default(),
    };
    upload_all(&mut bridge, &prepared(root), &inv).unwrap();
    std::fs::read_to_string(record).unwrap()
}

#[test]
fn home_agent_md_is_uploaded_to_the_same_path_only_when_it_exists() {
    let tmp = tempfile::tempdir().unwrap();
    let malvin_home = tmp.path().join(crate::MALVIN_USER_HOME_DIR);
    let agent_md = crate::home_agent_md::home_agent_md_path_in(&malvin_home);
    let absent = recorded_uploads(tmp.path(), "absent");
    assert!(absent.contains("config.toml") && !absent.contains("AGENT.md"));

    std::fs::create_dir_all(&malvin_home).unwrap();
    std::fs::write(&agent_md, "Speak plainly.\n").unwrap();
    let present = recorded_uploads(tmp.path(), "present");
    let remote = format!("\"remote\":\"{}\"", agent_md.display());
    assert!(present.contains(&remote), "{present}");
}
