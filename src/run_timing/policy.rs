pub const RUN_TIMING_JSON_FILE: &str = "run_timing.json";

pub const RUN_TIMING_SUMMARY_PREFIX: &str = "TIMING: ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimingPhase {
    Implement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AcpStepProxy {
    #[default]
    Idle,
    OpenBatch,
    TrailingAssistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CostPolicy {
    #[default]
    EstimateFromRates,
    Zero,
}

#[must_use]
pub const fn cost_policy_for_model(_model: &str) -> CostPolicy {
    CostPolicy::EstimateFromRates
}
