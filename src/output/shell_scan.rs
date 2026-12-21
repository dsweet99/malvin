use super::shell_heredoc::{DelimiterReader, PendingHereDocs, ends_word};

const NO_CHAR: char = '\0';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Context {
    Plain,
    Single,
    Double,
    Substitution,
    Backtick,
    Comment,
    HereDoc { expands: bool },
}

#[derive(Debug, Default)]
pub(super) struct ShellScanner {
    stack: Vec<Context>,
    escaped: bool,
    prev: Option<char>,
    mid_word: bool,
    delimiter: Option<DelimiterReader>,
    heredocs: PendingHereDocs,
}

impl ShellScanner {
    pub(super) fn context(&self) -> Context {
        self.stack.last().copied().unwrap_or(Context::Plain)
    }

    pub(super) fn feed(&mut self, text: &str) {
        for ch in text.chars() {
            self.step(ch);
        }
    }

    fn step(&mut self, ch: char) {
        if self.read_delimiter(ch) || self.end_heredoc(ch) {
            return;
        }
        let prev = self.prev.take().unwrap_or(NO_CHAR);
        let escaped = std::mem::take(&mut self.escaped);
        if !escaped {
            self.step_live(ch, prev);
        }
        self.mid_word = escaped || !ends_word(ch);
        self.prev = (!escaped && self.delimiter.is_none()).then_some(ch);
    }

    fn read_delimiter(&mut self, ch: char) -> bool {
        let Some(reader) = self.delimiter.as_mut() else {
            return false;
        };
        if !reader.ends_before(ch) {
            return true;
        }
        if let Some(reader) = self.delimiter.take() {
            self.heredocs.announce(reader);
        }
        false
    }

    fn end_heredoc(&mut self, ch: char) -> bool {
        if !matches!(self.context(), Context::HereDoc { .. }) || !self.heredocs.ends_body_at(ch) {
            return false;
        }
        self.stack.pop();
        self.escaped = false;
        self.prev = None;
        self.start_heredoc();
        true
    }

    fn start_heredoc(&mut self) {
        let in_heredoc = self
            .stack
            .iter()
            .any(|context| matches!(context, Context::HereDoc { .. }));
        if let Some(expands) = self.heredocs.next_expands().filter(|_| !in_heredoc) {
            self.stack.push(Context::HereDoc { expands });
        }
    }

    fn step_live(&mut self, ch: char, prev: char) {
        match self.context() {
            Context::Single => {
                self.close_on(ch, '\'');
            }
            Context::Double => {
                if !self.close_on(ch, '"') {
                    let _ = self.step_meta(ch, prev);
                }
            }
            Context::Backtick => self.step_nested(ch, '`', prev),
            Context::Substitution => self.step_nested(ch, ')', prev),
            Context::Comment => {
                if self.close_on(ch, '\n') {
                    self.start_heredoc();
                }
            }
            Context::HereDoc { expands: true } => {
                let _ = self.step_meta(ch, prev);
            }
            Context::HereDoc { expands: false } => {}
            Context::Plain => self.step_open(ch, prev),
        }
    }

    fn close_on(&mut self, ch: char, close: char) -> bool {
        let closes = ch == close;
        if closes {
            self.stack.pop();
        }
        closes
    }

    fn step_nested(&mut self, ch: char, close: char, prev: char) {
        if !self.close_on(ch, close) {
            self.step_open(ch, prev);
        }
    }

    fn step_meta(&mut self, ch: char, prev: char) -> bool {
        match ch {
            '\\' => self.escaped = true,
            '(' if prev == '$' => self.stack.push(Context::Substitution),
            '`' => self.stack.push(Context::Backtick),
            _ => return false,
        }
        true
    }

    fn step_open(&mut self, ch: char, prev: char) {
        if self.step_meta(ch, prev) {
            return;
        }
        match ch {
            '\'' => self.stack.push(Context::Single),
            '"' => self.stack.push(Context::Double),
            '#' if !self.mid_word => self.stack.push(Context::Comment),
            '<' if prev == '<' => self.delimiter = Some(DelimiterReader::default()),
            '\n' => self.start_heredoc(),
            _ => {}
        }
    }
}
