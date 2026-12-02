#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct CostBreakdown {
    pub(crate) input: f64,
    pub(crate) output: f64,
    pub(crate) read: f64,
    pub(crate) write: f64,
    pub(crate) total: f64,
}

impl CostBreakdown {
    pub(crate) const fn from_components(
        cost_in: f64,
        cost_out: f64,
        cost_read: f64,
        cost_write: f64,
    ) -> Self {
        Self {
            input: cost_in,
            output: cost_out,
            read: cost_read,
            write: cost_write,
            total: cost_in + cost_out + cost_read + cost_write,
        }
    }

    pub(crate) fn accumulate(slot: &mut Option<Self>, add: Self) {
        let acc = slot.get_or_insert_with(Self::default);
        acc.input += add.input;
        acc.output += add.output;
        acc.read += add.read;
        acc.write += add.write;
        acc.total += add.total;
    }

    pub(crate) fn add_delta(slot: &mut Option<Self>, now: Option<Self>, was: Option<Self>) {
        let Some(now) = now else {
            return;
        };
        let was = was.unwrap_or_default();
        let acc = slot.get_or_insert_with(Self::default);
        acc.input += now.input - was.input;
        acc.output += now.output - was.output;
        acc.read += now.read - was.read;
        acc.write += now.write - was.write;
        acc.total += now.total - was.total;
    }

    pub(crate) fn to_json(self) -> serde_json::Value {
        serde_json::json!({
            "cost_in": self.input,
            "cost_out": self.output,
            "cost_read": self.read,
            "cost_write": self.write,
            "cost_tot": self.total,
        })
    }
}
