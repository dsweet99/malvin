use crate::artifacts::AgentDirs;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::artifacts::RunArtifacts;
use crate::prompt_stratification::WorkflowRenderContext;
#[cfg(test)]
use crate::prompts::{PromptError, PromptStore};

pub(crate) fn insert_formatted(
    ctx: &mut HashMap<String, String>,
    key: &str,
    path: &Path,
    base: &Path,
) {
    ctx.insert(key.to_string(), format_prompt_path(path, base));
}

fn insert_quality_gates_log_paths(
    context: &mut HashMap<String, String>,
    artifacts: &RunArtifacts,
    base: &Path,
) {
    let path = format_prompt_path(&artifacts.quality_gates_log_path(), base);
    context.insert("quality_gates_log".to_string(), path.clone());
    context.insert("quality_gates_path".to_string(), path);
}

fn insert_review_artifact_paths(
    context: &mut HashMap<String, String>,
    artifacts: &RunArtifacts,
    base: &Path,
) {
    insert_formatted(
        context,
        "review_path",
        &artifacts.artifact_review_md(),
        base,
    );
    insert_formatted(
        context,
        "review_prep_path",
        &artifacts.review_prep_md(),
        base,
    );
    insert_formatted(
        context,
        "result_path",
        &artifacts.artifact_result_md(),
        base,
    );
    insert_formatted(
        context,
        "review_requirements_path",
        &crate::artifacts::review_requirements_json(artifacts),
        base,
    );
}

fn insert_run_meta_and_workspace_paths(
    context: &mut HashMap<String, String>,
    artifacts: &RunArtifacts,
    base: &Path,
) {
    let run_meta_dir = artifacts
        .run_dir
        .join("_run")
        .canonicalize()
        .unwrap_or_else(|_| artifacts.run_dir.join("_run"));
    insert_formatted(context, "run_meta_dir", &run_meta_dir, base);
    insert_formatted(context, "exp_log", &artifacts.exp_log_path(), base);
    insert_formatted(
        context,
        "advice_path",
        &crate::malvin_advice_path(base),
        base,
    );
    insert_formatted(context, "malvin_output_path", &artifacts.run_dir, base);
    insert_formatted(context, "workspace_dir", &artifacts.run_dir, base);
    let dirs = AgentDirs(artifacts);
    insert_formatted(context, "main_trace_path", &dirs.main(), base);
    insert_formatted(context, "lite_trace_path", &dirs.lite(), base);
    insert_formatted(context, "logs_dir", &crate::malvin_logs_root(base), base);
}

fn insert_artifact_paths(context: &mut HashMap<String, String>, artifacts: &RunArtifacts) {
    let base = &artifacts.work_dir;
    insert_formatted(context, "plan_path", &artifacts.plan_path, base);
    insert_formatted(context, "user_request_path", &artifacts.plan_path, base);
    insert_run_meta_and_workspace_paths(context, artifacts, base);
    insert_review_artifact_paths(context, artifacts, base);
    insert_quality_gates_log_paths(context, artifacts, base);
}

fn insert_current_state(
    context: &mut HashMap<String, String>,
    artifacts: &RunArtifacts,
    iteration: Option<usize>,
) {
    context.insert(
        "current_state".to_string(),
        crate::current_state::format_current_state(iteration, Some(artifacts)),
    );
}

#[must_use]
pub fn format_malvin_command(model: &str) -> String {
    format!("malvin --model={model}")
}

#[derive(Clone, Copy, Debug)]
pub struct PromptModelOpts<'a> {
    pub model: &'a str,
}

impl<'a> PromptModelOpts<'a> {
    #[must_use]
    pub const fn new(model: &'a str) -> Self {
        Self { model }
    }
}

pub const PI_HEADER_MD: &str = include_str!("../assets/prompts/pi_header.md");
pub const FACTS_HEADER_MD: &str = include_str!("../assets/prompts/facts_header.md");

#[must_use]
pub fn format_facts_insert(facts_enabled: bool) -> String {
    if facts_enabled {
        FACTS_HEADER_MD.trim_end().to_string()
    } else {
        String::new()
    }
}

#[must_use]
pub fn format_pi_extra(model: &str) -> String {
    if crate::config::model_id::parse_model_id(model).is_ok_and(|m| m.is_pi()) {
        PI_HEADER_MD.to_string()
    } else {
        String::new()
    }
}

pub const AGENTS_MD_FILENAME: &str = "AGENTS.md";

#[must_use]
pub fn format_agents_md_insert(work_dir: &Path) -> String {
    let path = work_dir.join(AGENTS_MD_FILENAME);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return String::new();
    };
    let body = raw.trim();
    if body.is_empty() {
        return String::new();
    }
    format!("## Workspace `{AGENTS_MD_FILENAME}`\n\n{body}\n")
}

fn insert_header_inserts(
    context: &mut HashMap<String, String>,
    artifacts: &RunArtifacts,
    model: &str,
) {
    context.insert("malvin_command".to_string(), format_malvin_command(model));
    context.insert("pi_extra".to_string(), format_pi_extra(model));
    context.insert(
        "malvin_advice".to_string(),
        crate::advice_registry::advice_list_text()
            .trim_end()
            .to_string(),
    );
    context.insert(
        "facts_insert".to_string(),
        format_facts_insert(crate::config::malvin_config_file::facts_enabled()),
    );
    context.insert(
        "agents_insert".to_string(),
        format_agents_md_insert(&artifacts.work_dir),
    );
}

#[must_use]
pub fn workflow_context_paths_only(artifacts: &RunArtifacts, model: &str) -> WorkflowRenderContext {
    workflow_context_for_iteration(artifacts, model, None)
}

#[must_use]
pub(crate) fn workflow_context_for_iteration(
    artifacts: &RunArtifacts,
    model: &str,
    iteration: Option<usize>,
) -> WorkflowRenderContext {
    let mut context = HashMap::new();
    insert_artifact_paths(&mut context, artifacts);
    insert_current_state(&mut context, artifacts, iteration);
    insert_header_inserts(&mut context, artifacts, model);
    WorkflowRenderContext::new(context)
}

#[cfg(test)]
pub fn workflow_context(
    artifacts: &RunArtifacts,
    prompts: &PromptStore,
    model: &str,
) -> Result<WorkflowRenderContext, PromptError> {
    let mut context = workflow_context_paths_only(artifacts, model);
    context.insert(
        "quality_gates".to_string(),
        crate::repo_gates::prompt_quality_gates_markdown_ephemeral(&artifacts.work_dir)
            .map_err(PromptError)?,
    );
    let _ = prompts;
    Ok(context)
}

fn resolve_path_against_base(path: &Path, base_r: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_r.join(path)
    };
    abs.canonicalize()
        .unwrap_or_else(|_| resolve_nonexistent_path(&abs))
}

fn resolve_nonexistent_path(abs: &Path) -> PathBuf {
    abs.ancestors()
        .find_map(|ancestor| {
            ancestor
                .canonicalize()
                .ok()
                .map(|canonical| match abs.strip_prefix(ancestor) {
                    Ok(tail) if !tail.as_os_str().is_empty() => canonical.join(tail),
                    _ => canonical,
                })
        })
        .unwrap_or_else(|| abs.to_path_buf())
}

#[cfg(test)]
pub(crate) fn resolve_prompt_context_path(
    context: &WorkflowRenderContext,
    key: &str,
    base: &Path,
    fallback: &Path,
) -> PathBuf {
    context.get(key).map_or_else(
        || resolve_path_against_base(fallback, base),
        |s| resolve_path_against_base(Path::new(s), base),
    )
}

#[cfg(test)]
#[must_use]
pub(crate) fn resolve_user_brief_path(
    artifacts: &RunArtifacts,
    context: &WorkflowRenderContext,
) -> PathBuf {
    resolve_prompt_context_path(
        context,
        "user_request_path",
        artifacts.work_dir.as_path(),
        &artifacts.plan_path,
    )
}

#[must_use]
pub fn format_prompt_path(path: &Path, base_dir: &Path) -> String {
    let base_r = base_dir
        .canonicalize()
        .unwrap_or_else(|_| base_dir.to_path_buf());
    let path_r = resolve_path_against_base(path, &base_r);
    path_r.strip_prefix(&base_r).map_or_else(
        |_| path_r.display().to_string(),
        |r| format!("./{}", r.display()),
    )
}

#[cfg(test)]
#[path = "workflow_context_tests.rs"]
mod workflow_context_tests;

#[cfg(test)]
#[path = "workflow_context_tests_tail.rs"]
mod workflow_context_tests_tail;
