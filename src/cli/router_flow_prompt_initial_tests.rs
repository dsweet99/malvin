use super::{RouterInitialPromptInput, build_router_initial_prompt};
use malvin::prompts::{HEADER_MD, PromptStore, ROUTER_A_MD};
use malvin::test_support::test_utils::with_isolated_home;

fn write_minimal_router_prompts(prompt_root: &std::path::Path) {
    std::fs::create_dir_all(prompt_root).expect("mkdir");
    write_router_prompt_files(prompt_root);
}

fn write_router_prompt_files(prompt_root: &std::path::Path) {
    let files = [
        (HEADER_MD, "HEADER_BODY {{ current_state }}\n"),
        (
            ROUTER_A_MD,
            "ROUTER_A {{ user_request_path }} {{ code_extra }} {{ audit_directive }}\n",
        ),
        ("router_code_extra.md", "CODE_EXTRA\n"),
        ("router_a_audit.md", "AUDIT\n"),
    ];
    for (name, content) in files {
        std::fs::write(prompt_root.join(name), content).expect("write prompt");
    }
}

#[test]
fn initial_prompt_joins_header_and_router_a_in_order() {
    with_isolated_home(|work| {
        let artifacts = malvin::artifacts::create_run_artifacts_from_text_opts(
            "req",
            Some(work),
            malvin::workspace::run_id::RunDirOptions::default(),
        )
        .expect("artifacts");
        let prompt_root = artifacts.run_dir.join("prompts");
        write_minimal_router_prompts(&prompt_root);
        crate::artifacts::record_gate_result(&artifacts, 1, false).expect("first gate failed");
        let store = PromptStore::with_root(prompt_root);
        let out = build_router_initial_prompt(RouterInitialPromptInput {
            iteration: 2,
            store: &store,
            artifacts: &artifacts,
            model: "grok:auto",
            gates: false,
            gates_just_ran: false,
            include_header: true,
        })
        .expect("initial");
        assert!(
            out.body
                .contains("quality gates did not pass after previous router session")
        );
        assert!(out.body.contains("HEADER_BODY"));
        assert!(out.body.contains("ROUTER_A"));
        let header_at = out.body.find("HEADER_BODY").expect("header");
        let a_at = out.body.find("ROUTER_A").expect("a");
        assert!(header_at < a_at);
        assert_eq!(
            out.stdout_label.split('+').collect::<Vec<_>>(),
            vec![HEADER_MD, ROUTER_A_MD]
        );
        assert_eq!(out.stdout_label, "header.md+router_a.md");
        assert_eq!(out.log_who, "router_initial");
        assert!(!out.body.contains("MBC2"));
    });
}

#[test]
fn initial_prompt_omits_header_when_not_included() {
    with_isolated_home(|work| {
        let artifacts = malvin::artifacts::create_run_artifacts_from_text_opts(
            "req",
            Some(work),
            malvin::workspace::run_id::RunDirOptions::default(),
        )
        .expect("artifacts");
        let prompt_root = artifacts.run_dir.join("prompts");
        write_minimal_router_prompts(&prompt_root);
        let store = PromptStore::with_root(prompt_root);
        let out = build_router_initial_prompt(RouterInitialPromptInput {
            iteration: 2,
            store: &store,
            artifacts: &artifacts,
            model: "grok:auto",
            gates: false,
            gates_just_ran: false,
            include_header: false,
        })
        .expect("initial");
        assert!(!out.body.contains("HEADER_BODY"));
        assert!(out.body.contains("ROUTER_A"));
        assert_eq!(
            out.stdout_label.split('+').collect::<Vec<_>>(),
            vec![ROUTER_A_MD]
        );
    });
}

#[test]
fn initial_prompt_includes_gates_and_audit() {
    with_isolated_home(|work| {
        let artifacts = malvin::artifacts::create_run_artifacts_from_text_opts(
            "req",
            Some(work),
            malvin::workspace::run_id::RunDirOptions::default(),
        )
        .expect("artifacts");
        malvin::seed_malvin_checks(artifacts.work_dir.as_path(), "echo INITIAL_GATE\n");
        let prompt_root = artifacts.run_dir.join("prompts");
        write_minimal_router_prompts(&prompt_root);
        let store = PromptStore::with_root(prompt_root);
        let out = build_router_initial_prompt(RouterInitialPromptInput {
            iteration: 2,
            store: &store,
            artifacts: &artifacts,
            model: "grok:auto",
            gates: true,
            gates_just_ran: false,
            include_header: true,
        })
        .expect("initial");
        assert!(out.body.contains("HEADER_BODY"));
        assert!(out.body.contains("ROUTER_A"));
        assert!(out.body.contains("AUDIT"));
        assert!(out.body.contains("echo INITIAL_GATE") || out.body.contains("CODE_EXTRA"));
        assert!(out.stdout_label.contains("router_a.md"));
    });
}

#[test]
fn home_agent_md_follows_header_verbatim_and_is_omitted_with_it() {
    with_isolated_home(|work| {
        let artifacts = malvin::artifacts::create_run_artifacts_from_text_opts(
            "req",
            Some(work),
            malvin::workspace::run_id::RunDirOptions::default(),
        )
        .expect("artifacts");
        let prompt_root = artifacts.run_dir.join("prompts");
        write_minimal_router_prompts(&prompt_root);
        let agent_md =
            malvin::home_agent_md::home_agent_md_path_in(&malvin::malvin_user_home_root());
        std::fs::write(agent_md, "Speak {{ plainly }}.\n").expect("AGENT.md");
        let store = PromptStore::with_root(prompt_root);
        let build = |include_header| {
            build_router_initial_prompt(RouterInitialPromptInput {
                iteration: 1,
                store: &store,
                artifacts: &artifacts,
                model: "grok:auto",
                gates: false,
                gates_just_ran: false,
                include_header,
            })
            .expect("initial")
        };
        let with_header = build(true);
        assert_eq!(with_header.stdout_label, "header.md+AGENT.md+router_a.md");
        let at = |text: &str| with_header.body.find(text).expect(text);
        assert!(at("HEADER_BODY") < at("Speak {{ plainly }}."));
        assert!(at("Speak {{ plainly }}.") < at("ROUTER_A"));

        let without_header = build(false);
        assert_eq!(without_header.stdout_label, ROUTER_A_MD);
        assert!(!without_header.body.contains("plainly"));
    });
}
