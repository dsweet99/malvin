use crate::run_timing::ToolKind;

pub(crate) const STD_TOOL_OTHER: &str = "other";

struct StdToolRow {
    std: &'static str,
    kind: ToolKind,
    aliases: &'static [&'static str],
}

const fn row(std: &'static str, kind: ToolKind, aliases: &'static [&'static str]) -> StdToolRow {
    StdToolRow { std, kind, aliases }
}

const STD_TOOLS: &[StdToolRow] = &[
    row(
        "shell",
        ToolKind::Execute,
        &[
            "shell",
            "bash",
            "runcommand",
            "execute",
            "powershell",
            "bashplaceholder",
            "commandexecution",
        ],
    ),
    row("read", ToolKind::Read, &["read", "readfile", "imageview"]),
    row(
        "write",
        ToolKind::Edit,
        &["write", "writefile", "createfile"],
    ),
    row(
        "edit",
        ToolKind::Edit,
        &[
            "edit",
            "editfile",
            "strreplace",
            "applypatch",
            "notebookedit",
            "multiedit",
            "filechange",
        ],
    ),
    row("delete", ToolKind::Edit, &["delete", "deletefile"]),
    row("grep", ToolKind::Search, &["grep", "rg", "search"]),
    row("glob", ToolKind::Search, &["glob", "find", "ls", "listdir"]),
    row("web_search", ToolKind::Search, &["websearch", "searchweb"]),
    row(
        "web_fetch",
        ToolKind::Search,
        &["webfetch", "fetch", "readurl"],
    ),
    row(
        "todo",
        ToolKind::Other,
        &["todowrite", "updatetodos", "updatesteps"],
    ),
    row(
        "agent",
        ToolKind::Other,
        &["agent", "task", "collabagenttoolcall"],
    ),
    row(
        "task_control",
        ToolKind::Other,
        &["taskstop", "managetask", "taskoutput"],
    ),
    row("skill", ToolKind::Other, &["skill"]),
    row("tool_search", ToolKind::Other, &["toolsearch"]),
    row("monitor", ToolKind::Other, &["monitor"]),
    row("schedule", ToolKind::Other, &["schedulewakeup", "sleep"]),
];

fn alias_key(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '_' && *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn lookup(name: Option<&str>) -> Option<&'static StdToolRow> {
    let key = alias_key(name?);
    STD_TOOLS.iter().find(|r| r.aliases.contains(&key.as_str()))
}

pub(crate) fn std_tool_name(name: Option<&str>) -> &'static str {
    lookup(name).map_or(STD_TOOL_OTHER, |r| r.std)
}

pub(crate) fn sdk_tool_kind(name: Option<&str>) -> ToolKind {
    lookup(name).map_or(ToolKind::Other, |r| r.kind)
}

#[cfg(test)]
#[path = "std_tool_tests.rs"]
mod tests;
