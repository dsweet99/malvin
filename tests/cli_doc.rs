const MALVIN_MD: &str = include_str!("../assets/prompts/docs/malvin.md");
const ROUTER_MD: &str = include_str!("../assets/prompts/docs/router.md");

fn isolated_home() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(tmp.path().join("home")).expect("mkdir home");
    tmp
}

fn malvin_cmd(home_root: &std::path::Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_malvin"));
    cmd.env("HOME", home_root.join("home"));
    cmd.env_remove("HERDR_ENV");
    cmd.env_remove("HERDR_SOCKET_PATH");
    cmd.env_remove("HERDR_PANE_ID");
    cmd
}

#[test]
fn malvin_doc_prints_overview_then_router() {
    let tmp = isolated_home();
    let output = malvin_cmd(tmp.path())
        .arg("--doc")
        .output()
        .expect("spawn malvin --doc");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let overview = MALVIN_MD.replace(
        "{{ env_settings }}",
        &malvin::env_settings::env_settings_doc(),
    );
    let expected = format!("{overview}\n---\n\n{ROUTER_MD}");
    assert_eq!(output.stdout.as_slice(), expected.as_bytes());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with(&overview));
    assert!(text.contains(ROUTER_MD));
    assert!(text.contains("| `MALVIN_ACP_RPC_TIMEOUT_SECS` |"));
    assert!(text.contains("# malvin (default route)"));
}

#[test]
fn malvin_code_is_not_a_documented_subcommand() {
    let tmp = isolated_home();
    let out = malvin_cmd(tmp.path())
        .args(["code", "--doc"])
        .output()
        .expect("spawn malvin code --doc");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("# malvin code"),
        "removed code workflow must not have --doc content: {stdout}"
    );
    assert!(stdout.contains("# malvin (top-level CLI)"));
}

#[test]
fn malvin_inspire_is_not_a_documented_subcommand() {
    let tmp = isolated_home();
    let out = malvin_cmd(tmp.path())
        .args(["inspire", "--doc"])
        .output()
        .expect("spawn malvin inspire --doc");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("# malvin inspire"),
        "removed inspire workflow must not have --doc content: {stdout}"
    );
    assert!(stdout.contains("# malvin (top-level CLI)"));
    let help = malvin_cmd(tmp.path())
        .arg("--help")
        .output()
        .expect("spawn malvin --help");
    assert!(help.status.success());
    let help_s = String::from_utf8_lossy(&help.stdout);
    assert!(
        !help_s.lines().any(|line| line.starts_with("  inspire ")),
        "top-level help must omit inspire: {help_s}"
    );
}

#[test]
fn bare_malvin_admin_shows_commands_with_descriptions_and_exits_zero() {
    let tmp = isolated_home();
    let out = malvin_cmd(tmp.path())
        .arg("admin")
        .output()
        .expect("spawn malvin admin");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Usage: malvin admin <COMMAND>"), "{s}");
    assert!(s.contains("Commands:"), "{s}");
    assert!(
        s.lines()
            .any(|l| l.starts_with("  models ") && l.contains("List available models")),
        "{s}"
    );
    assert!(
        s.lines()
            .any(|l| l.starts_with("  reset-herdr ") && l.contains("Reset herdr agent state")),
        "{s}"
    );
    assert!(!s.contains("Options:"), "{s}");
}

#[test]
fn bare_malvin_shows_commands_only_and_exits_zero() {
    let tmp = isolated_home();
    let bare = malvin_cmd(tmp.path()).output().expect("spawn malvin");
    let help = malvin_cmd(tmp.path())
        .arg("--help")
        .output()
        .expect("spawn malvin --help");
    assert!(
        bare.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&bare.stderr)
    );
    assert!(help.status.success());
    let bare_s = String::from_utf8_lossy(&bare.stdout);
    let help_s = String::from_utf8_lossy(&help.stdout);
    assert_ne!(
        bare.stdout, help.stdout,
        "bare malvin must not duplicate full --help"
    );
    assert!(bare_s.contains("Commands:"), "bare stdout: {bare_s}");
    assert!(
        bare_s.contains("[REQUEST]"),
        "bare stdout must show [REQUEST] usage: {bare_s}"
    );
    assert!(
        bare_s.contains("<COMMAND>"),
        "bare stdout must show <COMMAND> usage: {bare_s}"
    );
    assert!(
        !bare_s.contains("tidy"),
        "bare stdout must not list removed tidy subcommand: {bare_s}"
    );
    assert!(
        !bare_s.lines().any(|line| line.starts_with("  code ")),
        "bare stdout must omit deprecated code subcommand: {bare_s}"
    );
    assert!(
        !bare_s.lines().any(|line| line.starts_with("  delight ")),
        "bare stdout must omit hidden delight subcommand: {bare_s}"
    );
    let command_names: Vec<&str> = bare_s
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("  ")?;
            if rest.is_empty() || rest.starts_with(' ') {
                return None;
            }
            rest.split_whitespace().next()
        })
        .collect();
    assert_eq!(
        command_names,
        ["admin"],
        "bare stdout command order: {bare_s}"
    );
    assert!(
        bare_s.contains("malvin --help"),
        "bare stdout must point to --help: {bare_s}"
    );
    assert!(
        !bare_s.contains("Options:"),
        "bare stdout must omit options: {bare_s}"
    );
    assert!(
        help_s.contains("Options:"),
        "full help must list options: {help_s}"
    );
    assert!(
        help_s.contains("--quiet") || help_s.contains("-q"),
        "full help must list global flags: {help_s}"
    );
    assert!(
        !help_s.split_whitespace().any(|w| {
            w == "--do"
                || w == "--watch"
                || w == "--verbose"
                || w == "--creative"
                || w.starts_with("--creative=")
                || w.starts_with("--do,")
        }),
        "full help must omit removed flags: {help_s}"
    );
    assert!(
        !help_s.contains("Bare malvin") && !help_s.contains("bare malvin"),
        "full help must omit bare-malvin notes: {help_s}"
    );
    assert!(
        !help_s.contains("--no-color"),
        "full help must not list removed --no-color: {help_s}"
    );
    assert!(
        !help_s.contains("--no-tee"),
        "full help must not list removed --no-tee: {help_s}"
    );
    assert!(
        !help_s.contains("--no-markdown"),
        "full help must not list removed --no-markdown: {help_s}"
    );
}

#[test]
fn malvin_help_usage_matches_mutually_exclusive_forms() {
    let tmp = isolated_home();
    let help = malvin_cmd(tmp.path())
        .arg("--help")
        .output()
        .expect("spawn malvin --help");
    assert!(help.status.success());
    let help_s = String::from_utf8_lossy(&help.stdout);
    assert!(
        help_s.contains("Usage: malvin [OPTION]... [REQUEST]"),
        "full help must show request usage form: {help_s}"
    );
    assert!(
        help_s.contains("malvin [OPTION]... <COMMAND>"),
        "full help must show command usage form: {help_s}"
    );
    assert!(
        !help_s.contains("[REQUEST] [COMMAND]"),
        "full help must not conflate request and command on one usage line: {help_s}"
    );
    assert!(
        help_s.contains("--gates")
            && !help_s.contains("bare malvin")
            && !help_s.split_whitespace().any(|w| w == "--do"),
        "full help must list gates and omit removed notes: {help_s}"
    );
}

#[test]
fn very_quiet_with_no_request_prints_nothing() {
    let tmp = isolated_home();
    for args in [["-qq"], ["--very-quiet"]] {
        let output = malvin_cmd(tmp.path()).args(args).output().expect("spawn");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "args={args:?} stderr={stderr}");
        assert!(stdout.is_empty(), "args={args:?} stdout={stdout}");
    }
}
