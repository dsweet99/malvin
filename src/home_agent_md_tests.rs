use super::{format_home_agent_md, home_agent_md_path_in};
use crate::test_support::test_utils::with_isolated_home;

#[test]
fn home_agent_md_is_labeled_when_present_and_empty_when_missing_or_blank() {
    with_isolated_home(|_| {
        let home = crate::malvin_user_home_root();
        std::fs::create_dir_all(&home).expect("malvin home");
        let path = home_agent_md_path_in(&home);
        assert_eq!(format_home_agent_md(), "", "missing file");
        std::fs::write(&path, " \n\t\n").expect("blank");
        assert_eq!(format_home_agent_md(), "", "blank file");
        std::fs::write(&path, "\nKeep {{ braces }}.\n\n").expect("body");
        assert_eq!(
            format_home_agent_md(),
            "## User `~/.malvinconf/AGENT.md`\n\nKeep {{ braces }}.\n"
        );
    });
}
