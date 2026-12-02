use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolKind {
    Read,
    Search,
    Edit,
    Execute,
    Other,
}

impl ToolKind {
    pub const ALL: [Self; 5] = [
        Self::Read,
        Self::Search,
        Self::Edit,
        Self::Execute,
        Self::Other,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Search => "search",
            Self::Edit => "edit",
            Self::Execute => "execute",
            Self::Other => "other",
        }
    }

    #[must_use]
    pub fn from_label(label: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == label)
            .unwrap_or(Self::Other)
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToolWalls([Duration; ToolKind::ALL.len()]);

impl ToolWalls {
    pub const fn add(&mut self, kind: ToolKind, d: Duration) {
        let slot = &mut self.0[kind.index()];
        *slot = slot.saturating_add(d);
    }

    #[must_use]
    pub const fn get(&self, kind: ToolKind) -> Duration {
        self.0[kind.index()]
    }

    #[must_use]
    pub fn total(&self) -> Duration {
        self.0
            .iter()
            .fold(Duration::ZERO, |acc, d| acc.saturating_add(*d))
    }

    pub fn add_delta(&mut self, now: &Self, was: &Self) {
        for kind in ToolKind::ALL {
            self.add(kind, now.get(kind).saturating_sub(was.get(kind)));
        }
    }

    #[must_use]
    pub fn to_ms_json(&self) -> serde_json::Value {
        let map = ToolKind::ALL
            .into_iter()
            .map(|kind| {
                let ms = u64::try_from(self.get(kind).as_millis()).unwrap_or(u64::MAX);
                (kind.as_str().to_string(), serde_json::Value::from(ms))
            })
            .collect();
        serde_json::Value::Object(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip_and_unknown_labels_are_other() {
        for kind in ToolKind::ALL {
            assert_eq!(ToolKind::from_label(kind.as_str()), kind);
        }
        assert_eq!(ToolKind::from_label("mystery"), ToolKind::Other);
        assert_eq!(ToolKind::from_label("Read"), ToolKind::Other);
    }

    #[test]
    fn walls_bucket_by_kind_and_fold_deltas() {
        let mut was = ToolWalls::default();
        was.add(ToolKind::Read, Duration::from_millis(5));
        let mut now = was;
        now.add(ToolKind::Read, Duration::from_millis(3));
        now.add(ToolKind::Edit, Duration::from_millis(7));
        let mut totals = ToolWalls::default();
        totals.add_delta(&now, &was);
        assert_eq!(totals.get(ToolKind::Read), Duration::from_millis(3));
        assert_eq!(totals.get(ToolKind::Edit), Duration::from_millis(7));
        assert_eq!(totals.total(), Duration::from_millis(10));
        let json = totals.to_ms_json();
        assert_eq!(json["edit"], 7);
        assert_eq!(json["other"], 0);
    }
}
