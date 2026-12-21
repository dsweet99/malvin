use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
struct HereDoc {
    delimiter: String,
    strip_tabs: bool,
    expands: bool,
}

impl HereDoc {
    fn ends_at(&self, line: &str) -> bool {
        let line = if self.strip_tabs {
            line.trim_start_matches('\t')
        } else {
            line
        };
        line == self.delimiter
    }
}

#[derive(Debug, Default)]
pub(super) struct PendingHereDocs {
    queue: VecDeque<HereDoc>,
    line: String,
}

impl PendingHereDocs {
    pub(super) fn announce(&mut self, reader: DelimiterReader) {
        self.queue.extend(reader.finish());
    }

    pub(super) fn next_expands(&self) -> Option<bool> {
        self.queue.front().map(|doc| doc.expands)
    }

    pub(super) fn ends_body_at(&mut self, ch: char) -> bool {
        if ch != '\n' {
            self.line.push(ch);
            return false;
        }
        let line = std::mem::take(&mut self.line);
        let ends = self.queue.front().is_some_and(|doc| doc.ends_at(&line));
        if ends {
            self.queue.pop_front();
        }
        ends
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum WordState {
    #[default]
    Start,
    Bare,
    Quoted(char),
    Escaped,
}

#[derive(Debug, Default)]
pub(super) struct DelimiterReader {
    word: String,
    state: WordState,
    strip_tabs: bool,
    quoted: bool,
}

impl DelimiterReader {
    pub(super) fn ends_before(&mut self, ch: char) -> bool {
        match self.state {
            WordState::Escaped => {
                self.word.push(ch);
                self.state = WordState::Bare;
            }
            WordState::Quoted(quote) => self.step_quoted(ch, quote),
            WordState::Start | WordState::Bare => return self.step_bare(ch),
        }
        false
    }

    fn finish(self) -> Option<HereDoc> {
        (!self.word.is_empty()).then(|| HereDoc {
            delimiter: self.word,
            strip_tabs: self.strip_tabs,
            expands: !self.quoted,
        })
    }

    fn step_quoted(&mut self, ch: char, quote: char) {
        if ch == quote {
            self.state = WordState::Bare;
        } else {
            self.word.push(ch);
        }
    }

    fn step_bare(&mut self, ch: char) -> bool {
        let first = std::mem::replace(&mut self.state, WordState::Bare) == WordState::Start;
        match ch {
            '-' if first => self.strip_tabs = true,
            ' ' | '\t' if self.word.is_empty() && !self.quoted => {}
            '\'' | '"' => {
                self.quoted = true;
                self.state = WordState::Quoted(ch);
            }
            '\\' => {
                self.quoted = true;
                self.state = WordState::Escaped;
            }
            _ if ends_word(ch) => return true,
            _ => self.word.push(ch),
        }
        false
    }
}

pub(super) fn ends_word(ch: char) -> bool {
    ch.is_whitespace() || ";&|()<>`".contains(ch)
}
