#[test]
fn agent_error_fmt_display_roundtrip() {
    use malvin::agent_process::AgentError;
    let _ = <AgentError as std::fmt::Display>::fmt;
    assert_eq!(
        format!("{}", AgentError::classified("contract")),
        "contract"
    );
}

#[test]
fn auth_error_fmt_display_roundtrip() {
    use malvin::agent_process::AuthError;
    let _ = AuthError;
    let _ = <AuthError as std::fmt::Display>::fmt;
    assert_eq!(format!("{}", AuthError("contract".into())), "contract");
}

#[test]
fn agent_io_options_type_witness() {
    use malvin::agent_process::AgentIoOptions;
    let io = AgentIoOptions {
        no_tee: true,
        raw_output: false,
        show_thoughts_on_stdout: false,
        emit_stdout_markdown: false,
        log_full_outgoing_prompts: false,
    };
    assert!(io.no_tee);
}
