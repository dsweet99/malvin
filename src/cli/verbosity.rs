#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verbosity {
    Normal,
    DmOnly,
    Silent,
}

impl Verbosity {
    #[must_use]
    pub(crate) const fn stdout_mode(self, markdown: bool) -> malvin::output::StdoutMode {
        match self {
            Self::Normal => malvin::output::StdoutMode::Normal,
            Self::DmOnly => malvin::output::StdoutMode::DmOnly { markdown },
            Self::Silent => malvin::output::StdoutMode::Silent,
        }
    }
}
