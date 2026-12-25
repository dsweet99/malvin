use super::collect_named_file_relpaths;
use std::path::PathBuf;

#[test]
fn one_pass_finds_each_name_at_every_depth_except_under_git() {
    crate::test_support::test_utils::with_isolated_home(|work| {
        crate::test_support::test_utils::git_init(work);
        std::fs::create_dir_all(work.join("a/b")).unwrap();
        std::fs::create_dir_all(work.join("VISION.md.d")).unwrap();
        for rel in [
            "VISION.md",
            "a/VISION.md",
            "a/b/.gitignore",
            "a/.gitignore",
            "a/b/VISION.md~",
            ".git/VISION.md",
        ] {
            std::fs::write(work.join(rel), "x\n").unwrap();
        }
        let [ignores, visions] = collect_named_file_relpaths(work, [".gitignore", "VISION.md"]);
        assert_eq!(
            ignores,
            ["a/.gitignore", "a/b/.gitignore"].map(PathBuf::from)
        );
        assert_eq!(visions, ["VISION.md", "a/VISION.md"].map(PathBuf::from));
    });
}

#[test]
fn outside_git_only_root_files_are_found() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path();
    std::fs::create_dir_all(work.join("a")).unwrap();
    std::fs::write(work.join("VISION.md"), "x\n").unwrap();
    std::fs::write(work.join("a/.gitignore"), "x\n").unwrap();
    let [ignores, visions] = collect_named_file_relpaths(work, [".gitignore", "VISION.md"]);
    assert!(ignores.is_empty());
    assert_eq!(visions, [PathBuf::from("VISION.md")]);
}

const VALID_CACHE_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# comment\n";

fn visions_with_cache_tag(tag_rel: &str, tag: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    crate::test_support::test_utils::with_isolated_home(|work| {
        crate::test_support::test_utils::git_init(work);
        std::fs::create_dir_all(work.join("out/deep")).unwrap();
        for rel in ["VISION.md", "out/VISION.md", "out/deep/VISION.md"] {
            std::fs::write(work.join(rel), "x\n").unwrap();
        }
        std::fs::write(work.join(tag_rel), tag).unwrap();
        let [visions] = collect_named_file_relpaths(work, ["VISION.md"]);
        found = visions;
    });
    found
}

fn every_vision() -> Vec<PathBuf> {
    ["VISION.md", "out/VISION.md", "out/deep/VISION.md"]
        .map(PathBuf::from)
        .to_vec()
}

#[test]
fn tagged_cache_directory_is_skipped_with_everything_below_it() {
    assert_eq!(
        visions_with_cache_tag("out/CACHEDIR.TAG", VALID_CACHE_TAG),
        [PathBuf::from("VISION.md")]
    );
}

#[test]
fn cache_tag_in_the_workspace_root_does_not_disable_protection() {
    assert_eq!(
        visions_with_cache_tag("CACHEDIR.TAG", VALID_CACHE_TAG),
        every_vision()
    );
}

#[test]
fn cache_tag_without_the_standard_signature_is_ignored() {
    for tag in [
        "",
        "Signature: 8a47",
        "Signature: 00000000000000000000000000000000\n",
    ] {
        assert_eq!(
            visions_with_cache_tag("out/CACHEDIR.TAG", tag),
            every_vision(),
            "tag {tag:?}"
        );
    }
}

#[test]
fn files_beside_a_cache_tag_are_skipped_in_any_listing_order() {
    crate::test_support::test_utils::with_isolated_home(|work| {
        crate::test_support::test_utils::git_init(work);
        std::fs::create_dir(work.join("out")).unwrap();
        for (rel, text) in [
            ("out/VISION.md", "x\n"),
            ("out/CACHEDIR.TAG", VALID_CACHE_TAG),
            ("out/.gitignore", "x\n"),
        ] {
            std::fs::write(work.join(rel), text).unwrap();
        }
        let found = collect_named_file_relpaths(work, [".gitignore", "VISION.md"]);
        assert_eq!(found, [Vec::<PathBuf>::new(), Vec::new()]);
    });
}
