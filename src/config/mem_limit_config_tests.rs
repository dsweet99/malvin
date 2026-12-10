use super::*;
use crate::malvin_home_config_path;
#[test]
fn parse_mem_limit_gb_reads_top_level_key_and_parse_mem_limit_gb_defaults_when_key_missing() {
    {
        let gb = parse_mem_limit_gb("mem_limit_gb = 2\n[logs]\nmax_age_days = 1\n").expect("parse");
        assert_eq!(gb, 2);
    }
    {
        let gb = parse_mem_limit_gb("[logs]\nmax_age_days = 1\n").expect("parse");
        assert_eq!(gb, default_mem_limit_gb());
    }
}
#[test]
fn parse_mem_limit_gb_rejects_zero_and_load_mem_limit_bytes_missing_config_uses_default() {
    {
        assert!(parse_mem_limit_gb("mem_limit_gb = 0\n").is_err());
    }
    {
        crate::test_support::test_utils::with_isolated_home(|_| {
            let bytes = load_mem_limit_bytes();
            assert_eq!(bytes, default_mem_limit_gb().saturating_mul(GIB));
        });
    }
}

#[test]
fn load_mem_limit_gb_reads_home_config() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, "mem_limit_gb = 6\n[logs]\nmax_age_days = 1\n").expect("write");
        assert_eq!(load_mem_limit_gb(), 6);
    });
}

#[test]
fn format_host_resources_line_mentions_memory_and_cpus() {
    let line = format_host_resources_line();
    assert!(line.starts_with("Memory: "));
    assert!(line.contains(", CPUs: "));
    let cpus = system_cpu_count().expect("cpus");
    assert!(cpus > 0);
    assert!(line.contains(&cpus.to_string()));
}
#[test]
fn format_memory_gib_rounds_near_whole_gib_and_system_total_memory_bytes_positive_on_host() {
    {
        assert!(format_host_resources_line().contains(" GiB, CPUs: "));
    }
    {
        let bytes = system_total_memory_bytes().expect("host mem");
        assert!(bytes >= GIB);
        #[cfg(target_os = "linux")]
        {
            assert!(linux_total_memory_bytes().is_some());
        }
        #[cfg(target_os = "macos")]
        {
            assert!(macos_total_memory_bytes().is_some());
        }
    }
}

#[test]
fn parse_mem_limit_gb_reports_every_value_that_is_not_a_positive_whole_number() {
    for (raw, shown) in [
        ("1.5", "1.5"),
        ("2.5", "2.5"),
        ("-1", "-1"),
        ("\"2GB\"", "\"2GB\""),
        ("true", "true"),
        ("0", "0"),
    ] {
        let err = parse_mem_limit_gb(&format!("mem_limit_gb = {raw}\n")).expect_err(raw);
        assert!(err.contains("positive whole number of GiB"), "{raw}: {err}");
        assert!(err.contains(&format!("(got {shown})")), "{raw}: {err}");
    }
    assert_eq!(parse_mem_limit_gb("mem_limit_gb = \"2\"\n"), Ok(2));
}

#[test]
fn memory_limit_is_fixed_for_the_process_after_first_read() {
    crate::test_support::test_utils::with_isolated_home(|_| {
        let path = malvin_home_config_path();
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, "mem_limit_gb = 2\n").expect("write");
        assert_eq!(load_mem_limit_gb(), 2);
        std::fs::write(&path, "mem_limit_gb = 7\n").expect("agent edits config mid-run");
        assert_eq!(
            load_mem_limit_gb(),
            2,
            "an edit during the run must not raise the limit"
        );
        assert_eq!(load_mem_limit_bytes(), 2 * GIB);
    });
}
