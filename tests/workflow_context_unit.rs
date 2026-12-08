mod common;

use std::path::Path;

use common::with_isolated_home;
use malvin::artifacts::create_run_artifacts;
use malvin::config::DEFAULT_CLI_MODEL;
use malvin::workflow_context::{format_prompt_path, workflow_context_paths_only};

fn workflow_context_paths_include_plan() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let plan = tmp.path().join("plan.md");
    std::fs::write(&plan, "p").expect("write");
    let artifacts = create_run_artifacts(&plan, Some(tmp.path())).expect("artifacts");
    let ctx = workflow_context_paths_only(&artifacts, DEFAULT_CLI_MODEL);
    assert!(ctx.contains_key("user_request_path"));
}

fn format_prompt_path_strips_base() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let plan = tmp.path().join("plan.md");
    std::fs::write(&plan, "p").expect("write");
    let s = format_prompt_path(&plan, tmp.path());
    assert!(s.starts_with("./"));
}

fn workflow_context_paths_include_exp_and_gates_log() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let plan = tmp.path().join("plan.md");
    std::fs::write(&plan, "p").expect("write");
    let artifacts = create_run_artifacts(&plan, Some(tmp.path())).expect("artifacts");
    let ctx = workflow_context_paths_only(&artifacts, DEFAULT_CLI_MODEL);
    assert!(ctx.contains_key("quality_gates_log"));
    assert!(ctx.contains_key("exp_log"));
}

fn workflow_context_paths_use_relative_prompt_paths() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let plan = tmp.path().join("plan.md");
    std::fs::write(&plan, "p").expect("write");
    let artifacts = create_run_artifacts(&plan, Some(tmp.path())).expect("artifacts");
    let ctx = workflow_context_paths_only(&artifacts, DEFAULT_CLI_MODEL);
    let plan = ctx.get("user_request_path").expect("user_request_path");
    assert!(
        plan.starts_with("./") || plan.starts_with('/'),
        "user_request_path should be workdir-relative or absolute (home logs), got {plan:?}"
    );
    for key in ["workspace_dir", "quality_gates_log", "exp_log", "logs_dir"] {
        let path = ctx.get(key).unwrap_or_else(|| panic!("missing {key}"));
        assert!(
            path.starts_with("./") || path.starts_with('/'),
            "{key} should be workdir-relative or absolute (home logs), got {path:?}"
        );
        assert!(
            path.contains(".malvin"),
            "{key} should reference malvin paths, got {path:?}"
        );
    }
}

fn workflow_context_paths_include_quality_gates_log_alias() {
    with_isolated_home(|work, _home| {
        let plan = work.join("plan.md");
        std::fs::write(&plan, "p").expect("write");
        let artifacts = create_run_artifacts(&plan, Some(work)).expect("artifacts");
        let ctx = workflow_context_paths_only(&artifacts, DEFAULT_CLI_MODEL);
        assert!(ctx.contains_key("quality_gates_log"));
    });
}

fn format_prompt_path_resolves_relative_under_work_dir() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let sub = tmp.path().join("nested");
    std::fs::create_dir_all(&sub).expect("mkdir");
    let plan = sub.join("plan.md");
    std::fs::write(&plan, "x").expect("write");
    let formatted = format_prompt_path(Path::new("nested/plan.md"), tmp.path());
    assert!(formatted.contains("plan.md"));
    assert!(formatted.starts_with("./"));
}

fn format_prompt_path_handles_non_canonical_file_path() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let plan = tmp.path().join("pending").join("plan.md");
    std::fs::create_dir_all(plan.parent().expect("parent")).expect("mkdir");
    let formatted = format_prompt_path(&plan, tmp.path());
    assert!(formatted.contains("plan.md"));
}

fn format_prompt_path_falls_back_when_outside_work_dir() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let outside = std::env::temp_dir().join(format!("malvin-outside-{}", std::process::id()));
    std::fs::write(&outside, "x").expect("write outside");
    let formatted = format_prompt_path(&outside, tmp.path());
    assert!(!formatted.starts_with("./"));
    let _ = std::fs::remove_file(&outside);
}

#[test]
fn merged_workflow_context_paths_include_plan() {
    with_isolated_home(|_, _| {
        workflow_context_paths_include_plan();
        workflow_context_paths_include_exp_and_gates_log();
        workflow_context_paths_use_relative_prompt_paths();
    });
    format_prompt_path_strips_base();
    workflow_context_paths_include_quality_gates_log_alias();
    format_prompt_path_resolves_relative_under_work_dir();
    format_prompt_path_handles_non_canonical_file_path();
    format_prompt_path_falls_back_when_outside_work_dir();
}
