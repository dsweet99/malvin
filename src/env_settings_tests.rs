use std::collections::BTreeSet;
use std::path::Path;

use super::*;

fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn quoted_malvin_names(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (start, _) in text.match_indices("\"MALVIN_") {
        let rest = &text[start + 1..];
        let len = rest
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .unwrap_or(rest.len());
        if len > "MALVIN_".len() && rest[len..].starts_with('"') {
            names.insert(rest[..len].to_string());
        }
    }
    names
}

#[test]
fn every_malvin_variable_named_in_the_source_is_registered() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![root.join("build.rs")];
    collect_rs_files(&root.join("src"), &mut files);
    let mut missing = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for name in quoted_malvin_names(&text) {
            if !name.starts_with(TEST_ONLY_PREFIX) && env_setting(&name).is_none() {
                missing.insert(format!("{name} ({})", file.display()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "add these to ENV_SETTINGS in src/env_settings.rs: {missing:?}"
    );
}

#[test]
fn names_are_unique_and_the_doc_lists_only_user_facing_ones() {
    let names: BTreeSet<&str> = ENV_SETTINGS.iter().map(|s| s.name).collect();
    assert_eq!(names.len(), ENV_SETTINGS.len());
    let doc = env_settings_doc();
    assert!(doc.contains("`MALVIN_ACP_RPC_TIMEOUT_SECS`"));
    assert!(doc.contains("`MALVIN_DM_INDEX`"));
    assert!(!doc.contains("MALVIN_CLAUDE_EFFORT"));
    assert_eq!(
        quoted_malvin_names(r#"a "MALVIN_TEST_X1" "__MALVIN_DONE__" "MALVIN_Y {}""#),
        BTreeSet::from(["MALVIN_TEST_X1".to_string()])
    );
}
