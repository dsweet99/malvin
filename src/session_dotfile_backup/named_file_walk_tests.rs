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
