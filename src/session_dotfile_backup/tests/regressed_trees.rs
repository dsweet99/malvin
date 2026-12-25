use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::artifacts::SessionDotfileBackups;
use crate::session_dotfile_backup::restore_regressed_trees;
use crate::test_support::test_utils::{git_init, with_isolated_home};

fn seed_tree(work: &Path) -> [PathBuf; 4] {
    git_init(work);
    std::fs::create_dir_all(work.join("sub")).unwrap();
    let files = [".gitignore", "VISION.md", "sub/.gitignore", "sub/VISION.md"];
    files.map(|rel| {
        let path = work.join(rel);
        std::fs::write(&path, format!("{rel}\n")).unwrap();
        path
    })
}

#[test]
fn unregressed_files_are_not_rewritten() {
    with_isolated_home(|work| {
        let paths = seed_tree(work);
        let anchor = SessionDotfileBackups::snapshot(work).unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        for path in &paths {
            std::fs::File::options()
                .write(true)
                .open(path)
                .and_then(|file| file.set_modified(old))
                .unwrap();
        }
        restore_regressed_trees(work, &anchor).unwrap();
        for path in &paths {
            let modified = path.metadata().unwrap().modified().unwrap();
            assert!(modified < SystemTime::now() - Duration::from_secs(1800));
        }
    });
}

#[test]
fn deleted_root_file_brings_back_its_whole_kind_only() {
    with_isolated_home(|work| {
        let [gitignore, vision, sub_gitignore, _] = seed_tree(work);
        let anchor = SessionDotfileBackups::snapshot(work).unwrap();
        std::fs::remove_file(&gitignore).unwrap();
        std::fs::write(&sub_gitignore, "agent\n").unwrap();
        std::fs::write(&vision, "agent\n").unwrap();
        std::fs::create_dir_all(work.join("new")).unwrap();
        std::fs::write(work.join("new/.gitignore"), "new\n").unwrap();
        restore_regressed_trees(work, &anchor).unwrap();
        let read = |path: &Path| std::fs::read_to_string(path).unwrap();
        assert_eq!(read(&gitignore), ".gitignore\n");
        assert_eq!(read(&sub_gitignore), "sub/.gitignore\n");
        assert_eq!(read(&vision), "agent\n");
        assert!(!work.join("new/.gitignore").exists());
    });
}

#[test]
fn restoring_a_deleted_root_file_leaves_tagged_build_output_alone() {
    with_isolated_home(|work| {
        let [gitignore, ..] = seed_tree(work);
        let anchor = SessionDotfileBackups::snapshot(work).unwrap();
        std::fs::remove_file(&gitignore).unwrap();
        std::fs::create_dir_all(work.join("out/pkg")).unwrap();
        std::fs::write(
            work.join("out/CACHEDIR.TAG"),
            "Signature: 8a477f597d28d172789f06886806bc55\n",
        )
        .unwrap();
        let built = work.join("out/pkg/.gitignore");
        std::fs::write(&built, "built\n").unwrap();
        restore_regressed_trees(work, &anchor).unwrap();
        assert!(gitignore.is_file());
        assert!(built.is_file());
    });
}
