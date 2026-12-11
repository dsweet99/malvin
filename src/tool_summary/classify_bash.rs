#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BashToolKind {
    Read,
    Search,
    Edit,
    Run,
}

pub fn classify_bash_command(cmd: &str) -> BashToolKind {
    let trimmed = cmd.trim();
    if trimmed.contains("sed -i") || trimmed.contains(">>") || trimmed.contains(" tee ") {
        return BashToolKind::Edit;
    }
    let first = trimmed.split_whitespace().next().unwrap_or("");
    match first {
        "cat" | "head" | "tail" => BashToolKind::Read,
        "rg" | "grep" | "find" => BashToolKind::Search,
        _ if trimmed.starts_with("sed -n") => BashToolKind::Read,
        _ => BashToolKind::Run,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classify_read_commands_and_classify_search_commands() {
        {
            assert_eq!(classify_bash_command("cat file.txt"), BashToolKind::Read);
            assert_eq!(classify_bash_command("head -n 5 foo"), BashToolKind::Read);
            assert_eq!(
                classify_bash_command("sed -n '1,5p' bar"),
                BashToolKind::Read
            );
        }
        {
            assert_eq!(classify_bash_command("rg pattern"), BashToolKind::Search);
            assert_eq!(classify_bash_command("grep foo *.rs"), BashToolKind::Search);
            assert_eq!(
                classify_bash_command("find . -name '*.rs'"),
                BashToolKind::Search
            );
        }
    }
    #[test]
    fn classify_edit_commands_and_classify_pipeline_falls_back_to_run() {
        {
            assert_eq!(
                classify_bash_command("sed -i 's/a/b/' f"),
                BashToolKind::Edit
            );
            assert_eq!(
                classify_bash_command("echo x >> out.txt"),
                BashToolKind::Edit
            );
        }
        {
            assert_eq!(
                classify_bash_command("curl https://x | jq ."),
                BashToolKind::Run
            );
        }
    }
}
