use super::{STD_TOOL_OTHER, STD_TOOLS, alias_key, sdk_tool_kind, std_tool_name};
use crate::run_timing::ToolKind;

#[test]
fn real_names_seen_in_traces_map_to_standard_names() {
    let cases = [
        ("Bash", "shell"),
        ("shell", "shell"),
        ("run_command", "shell"),
        ("bash_placeholder", "shell"),
        ("Read", "read"),
        ("read_file", "read"),
        ("Write", "write"),
        ("write_file", "write"),
        ("Edit", "edit"),
        ("edit_file", "edit"),
        ("strReplace", "edit"),
        ("grep", "grep"),
        ("glob", "glob"),
        ("WebSearch", "web_search"),
        ("webSearch", "web_search"),
        ("search_web", "web_search"),
        ("WebFetch", "web_fetch"),
        ("updateTodos", "todo"),
        ("update_steps", "todo"),
        ("Agent", "agent"),
        ("TaskStop", "task_control"),
        ("manage_task", "task_control"),
        ("ToolSearch", "tool_search"),
        ("ScheduleWakeup", "schedule"),
    ];
    for (real, std) in cases {
        assert_eq!(std_tool_name(Some(real)), std, "{real}");
    }
}

#[test]
fn unknown_or_missing_names_are_other() {
    assert_eq!(std_tool_name(None), STD_TOOL_OTHER);
    assert_eq!(std_tool_name(Some("")), STD_TOOL_OTHER);
    assert_eq!(std_tool_name(Some("mcp__x__y")), STD_TOOL_OTHER);
    assert_eq!(sdk_tool_kind(Some("mystery")), ToolKind::Other);
}

#[test]
fn kinds_follow_the_standard_name() {
    assert_eq!(sdk_tool_kind(Some("run_command")), ToolKind::Execute);
    assert_eq!(sdk_tool_kind(Some("write_file")), ToolKind::Edit);
    assert_eq!(sdk_tool_kind(Some("webSearch")), ToolKind::Search);
    assert_eq!(sdk_tool_kind(Some("imageView")), ToolKind::Read);
}

#[test]
fn table_aliases_are_normalized_and_unique() {
    let mut seen = std::collections::HashSet::new();
    for row in STD_TOOLS {
        for alias in row.aliases {
            assert_eq!(alias_key(alias), *alias, "alias not normalized: {alias}");
            assert!(seen.insert(*alias), "duplicate alias: {alias}");
        }
    }
}
