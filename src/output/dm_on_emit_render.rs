use super::shell_scan::{Context, ShellScanner};

const PLACEHOLDER: &str = "{body}";
const ATTACHMENT_PLACEHOLDER: &str = "{attachment}";

const BODY_PARAM: u8 = 1;
const ATTACHMENT_PARAM: u8 = 2;

pub(super) struct Rendered {
    pub(super) script: String,
    pub(super) reads_body: bool,
}

pub(super) fn render_on_emit(template: &str) -> Rendered {
    let mut script = String::new();
    let mut reads_body = false;
    let mut scanner = ShellScanner::default();
    let mut rest = template;
    while let Some((index, placeholder, param)) = next_placeholder(rest) {
        let before = &rest[..index];
        scanner.feed(before);
        script.push_str(before);
        match param_reference(param, scanner.context()) {
            Some(reference) => {
                reads_body |= param == BODY_PARAM;
                script.push_str(&reference);
            }
            None => script.push_str(placeholder),
        }
        scanner.feed(placeholder);
        rest = &rest[index + placeholder.len()..];
    }
    script.push_str(rest);
    Rendered { script, reads_body }
}

fn param_reference(param: u8, context: Context) -> Option<String> {
    match context {
        Context::Single => Some(format!("'\"${{{param}}}\"'")),
        Context::Double | Context::HereDoc { expands: true } => Some(format!("${{{param}}}")),
        Context::Plain | Context::Substitution | Context::Backtick => {
            Some(format!("\"${{{param}}}\""))
        }
        Context::Comment | Context::HereDoc { expands: false } => None,
    }
}

fn next_placeholder(template: &str) -> Option<(usize, &'static str, u8)> {
    [
        (PLACEHOLDER, BODY_PARAM),
        (ATTACHMENT_PLACEHOLDER, ATTACHMENT_PARAM),
    ]
    .into_iter()
    .filter_map(|(placeholder, param)| {
        template
            .find(placeholder)
            .map(|index| (index, placeholder, param))
    })
    .min_by_key(|(index, _, _)| *index)
}

#[cfg(test)]
#[path = "dm_on_emit_render_tests.rs"]
mod tests;
