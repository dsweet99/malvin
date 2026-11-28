pub(super) const PLACEHOLDER: &str = "{body}";
const ATTACHMENT_PLACEHOLDER: &str = "{attachment}";

pub(super) const BODY_PARAM: u8 = 1;
const ATTACHMENT_PARAM: u8 = 2;

pub(super) fn render_on_emit(template: &str) -> String {
    let mut rendered = String::new();
    let mut scanner = QuoteScanner::default();
    let mut rest = template;
    while let Some((index, placeholder, param)) = next_placeholder(rest) {
        let before = &rest[..index];
        scanner.feed(before);
        rendered.push_str(before);
        rendered.push_str(&param_reference(param, scanner.context()));
        rest = &rest[index + placeholder.len()..];
    }
    rendered.push_str(rest);
    rendered
}

fn param_reference(param: u8, context: Context) -> String {
    match context {
        Context::Single => format!("'\"${{{param}}}\"'"),
        Context::Double => format!("${{{param}}}"),
        Context::Plain | Context::Substitution | Context::Backtick => {
            format!("\"${{{param}}}\"")
        }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Plain,
    Single,
    Double,
    Substitution,
    Backtick,
}

#[derive(Debug, Default)]
struct QuoteScanner {
    stack: Vec<Context>,
    escaped: bool,
    after_dollar: bool,
}

impl QuoteScanner {
    fn context(&self) -> Context {
        self.stack.last().copied().unwrap_or(Context::Plain)
    }

    fn feed(&mut self, text: &str) {
        for ch in text.chars() {
            self.step(ch);
        }
    }

    fn step(&mut self, ch: char) {
        let after_dollar = std::mem::take(&mut self.after_dollar);
        if std::mem::take(&mut self.escaped) {
            return;
        }
        match (self.context(), ch) {
            (Context::Single, '\'') | (Context::Double, '"') | (Context::Backtick, '`') => {
                self.stack.pop();
            }
            (Context::Single, _) => {}
            (_, '\\') => self.escaped = true,
            (_, '$') => self.after_dollar = true,
            (_, '(') if after_dollar => self.stack.push(Context::Substitution),
            (_, '`') => self.stack.push(Context::Backtick),
            (Context::Double, _) => {}
            (Context::Substitution, ')') => {
                self.stack.pop();
            }
            (_, '\'') => self.stack.push(Context::Single),
            (_, '"') => self.stack.push(Context::Double),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "dm_on_emit_render_tests.rs"]
mod tests;
