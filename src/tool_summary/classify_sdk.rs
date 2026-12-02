use crate::run_timing::ToolKind;

pub(crate) fn sdk_tool_kind(name: Option<&str>) -> ToolKind {
    match name.unwrap_or("").to_ascii_lowercase().as_str() {
        "read" | "read_file" | "imageview" => ToolKind::Read,
        "grep" | "search" | "glob" | "find" | "rg" | "websearch" | "webfetch" => ToolKind::Search,
        "shell" | "bash" | "powershell" | "execute" => ToolKind::Execute,
        "edit" | "write" | "strreplace" | "delete" | "applypatch" => ToolKind::Edit,
        _ => ToolKind::Other,
    }
}
