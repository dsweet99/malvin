use super::{
    FactAgentSpec, build_fact_agent_prompt, fact_agent_prompt, pick_fact_prompt,
    start_fact_agent_watch_if_enabled, start_fact_agent_watch_with,
};
use malvin::artifacts::RunArtifacts;
use malvin::prompts::PromptStore;
use malvin::slow_task_watch::WatchedPromptFlag;
use std::time::Duration;

fn artifacts(dir: &std::path::Path) -> RunArtifacts {
    let run_dir = dir.join("run");
    std::fs::create_dir_all(&run_dir).unwrap();
    RunArtifacts {
        plan_path: run_dir.join("plan.md"),
        run_dir,
        work_dir: dir.to_path_buf(),
    }
}

#[test]
fn prompt_is_header_then_fact_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let store = PromptStore::default_store();
    for name in ["new_fact.md", "tidy_facts.md"] {
        let prompt = build_fact_agent_prompt(&store, &artifacts(dir.path()), "m", name).unwrap();
        let fact = store
            .render_prompt_only(name, &std::collections::HashMap::new())
            .unwrap();
        assert!(prompt.contains("# Know thyself"), "{prompt:.80}");
        assert!(prompt.ends_with(fact.trim()));
    }
    let chosen = fact_agent_prompt(&store, &artifacts(dir.path()), "m").unwrap();
    assert!(chosen.contains("# Know thyself"), "{chosen:.80}");
}

#[test]
fn pick_fact_prompt_boundaries_and_ratio() {
    assert_eq!(pick_fact_prompt(0), "new_fact.md");
    assert_eq!(pick_fact_prompt(49), "new_fact.md");
    assert_eq!(pick_fact_prompt(50), "tidy_facts.md");
    assert_eq!(pick_fact_prompt(99), "tidy_facts.md");
    let new = (0..100)
        .filter(|r| pick_fact_prompt(*r) == "new_fact.md")
        .count();
    assert_eq!(new, 50);
}

#[tokio::test]
async fn watch_can_be_started_and_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let store = PromptStore::default_store();
    let artifacts = artifacts(dir.path());
    let models = malvin::config::model_list::ModelList::new(vec![
        malvin::config::model_id::parse_model_id(malvin::config::DEFAULT_CLI_MODEL).unwrap(),
    ])
    .unwrap();
    let spec = FactAgentSpec {
        store: &store,
        artifacts: &artifacts,
        models: &models,
    };
    let flag = WatchedPromptFlag::default();
    let _watch = start_fact_agent_watch_with(
        &spec,
        &flag,
        (Duration::from_secs(60), Duration::from_secs(1)),
    );
}

#[tokio::test]
async fn watch_starts_only_when_facts_flag_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let store = PromptStore::default_store();
    let artifacts = artifacts(dir.path());
    let models = malvin::config::model_list::ModelList::new(vec![
        malvin::config::model_id::parse_model_id(malvin::config::DEFAULT_CLI_MODEL).unwrap(),
    ])
    .unwrap();
    let spec = FactAgentSpec {
        store: &store,
        artifacts: &artifacts,
        models: &models,
    };
    let flag = WatchedPromptFlag::default();
    assert!(start_fact_agent_watch_if_enabled(&spec, &flag, false).is_none());
    assert!(start_fact_agent_watch_if_enabled(&spec, &flag, true).is_some());
}

#[test]
fn prompt_places_home_agent_md_between_header_and_fact_prompt() {
    malvin::test_support::test_utils::with_isolated_home(|work| {
        let home = malvin::malvin_user_home_root();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            malvin::home_agent_md::home_agent_md_path_in(&home),
            "Speak plainly.\n",
        )
        .unwrap();
        let store = PromptStore::default_store();
        let prompt = build_fact_agent_prompt(&store, &artifacts(work), "m", "new_fact.md").unwrap();
        let (header, rest) = prompt.split_once("Speak plainly.").expect("AGENT.md body");
        assert!(header.contains("END MALVIN_HEADER"));
        let fact = store
            .render_prompt_only("new_fact.md", &std::collections::HashMap::new())
            .unwrap();
        assert_eq!(rest.trim(), fact.trim());
    });
}
