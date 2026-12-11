#![allow(unsafe_code)]

#[test]
fn user_home_dir_prefers_home_then_userprofile() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    let _env = crate::test_support::test_utils::SavedEnvVars::capture(&["HOME", "USERPROFILE"]);

    unsafe {
        std::env::set_var("HOME", "/tmp/custom-home");
        std::env::remove_var("USERPROFILE");
    }
    assert_eq!(
        crate::workspace::user_home::user_home_dir(),
        std::path::PathBuf::from("/tmp/custom-home")
    );

    unsafe {
        std::env::set_var("USERPROFILE", "/tmp/fallback-userprofile");
        std::env::remove_var("HOME");
    }
    assert_eq!(
        crate::workspace::user_home::user_home_dir(),
        std::path::PathBuf::from("/tmp/fallback-userprofile")
    );

    unsafe {
        std::env::remove_var("HOME");
        std::env::set_var("USERPROFILE", "/tmp/ignored");
    }
    assert_eq!(
        crate::workspace::user_home::user_home_dir(),
        std::path::PathBuf::from("/tmp/ignored")
    );
}

#[test]
fn user_home_dir_falls_back_to_temp_dir() {
    let _lock = crate::test_support::test_utils::test_env_lock();
    let _env = crate::test_support::test_utils::SavedEnvVars::capture(&["HOME", "USERPROFILE"]);

    unsafe {
        std::env::remove_var("HOME");
        std::env::remove_var("USERPROFILE");
    }
    let home = crate::workspace::user_home::user_home_dir();
    assert_eq!(home, std::env::temp_dir());
}
