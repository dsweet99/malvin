use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::policy::{AcpStepProxy, CostPolicy, TimingPhase};
use super::cost_breakdown::CostBreakdown;
use super::tool_kind::{ToolKind, ToolWalls};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunCounters {
    pub(crate) llm_wait: Duration,
    pub(crate) tool_walls: ToolWalls,
    pub(crate) steps: u64,
    pub(crate) tokens_in: Option<u64>,
    pub(crate) tokens_out: Option<u64>,
    pub(crate) cache_read: Option<u64>,
    pub(crate) cache_write: Option<u64>,
    pub(crate) reasoning: Option<u64>,
}

impl RunCounters {
    pub(crate) fn add_delta(&mut self, now: &Self, was: &Self) {
        self.llm_wait = self
            .llm_wait
            .saturating_add(now.llm_wait.saturating_sub(was.llm_wait));
        self.tool_walls.add_delta(&now.tool_walls, &was.tool_walls);
        self.steps = self.steps.saturating_add(now.steps.saturating_sub(was.steps));
        add_u64_delta(&mut self.tokens_in, now.tokens_in, was.tokens_in);
        add_u64_delta(&mut self.tokens_out, now.tokens_out, was.tokens_out);
        add_u64_delta(&mut self.cache_read, now.cache_read, was.cache_read);
        add_u64_delta(&mut self.cache_write, now.cache_write, was.cache_write);
        add_u64_delta(&mut self.reasoning, now.reasoning, was.reasoning);
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ledger {
    pub(crate) counters: RunCounters,
    pub(crate) cost: Option<CostBreakdown>,
}

impl Ledger {
    pub(crate) fn add_delta(&mut self, now: &Self, was: &Self) {
        self.counters.add_delta(&now.counters, &was.counters);
        CostBreakdown::add_delta(&mut self.cost, now.cost, was.cost);
    }
}

fn add_u64_delta(slot: &mut Option<u64>, now: Option<u64>, was: Option<u64>) {
    let Some(current) = now else {
        return;
    };
    let delta = current.saturating_sub(was.unwrap_or(0));
    *slot = Some(slot.unwrap_or(0).saturating_add(delta));
}

#[derive(Debug, Clone)]
pub struct RunTiming {
    pub(super) wall_start: Option<Instant>,
    pub(super) wall_end: Option<Instant>,
    pub(crate) counters: RunCounters,
    pub(super) agent_retry_backoff: Duration,
    pub(super) implement: Duration,
    pub(super) implement_display_name: &'static str,
    pub(crate) ledger_cursor: Ledger,
    pub(crate) tx_costs: Vec<f64>,
    pub(crate) unknown_tx_count: u32,
    pub(crate) token_cost_rates: crate::config::malvin_config_file::TokenCostRates,
    pub(crate) cost_policy: CostPolicy,
    pub(crate) reported_cost_in: Option<f64>,
    pub(crate) reported_cost_out: Option<f64>,
    pub(crate) reported_cost_read: Option<f64>,
    pub(crate) reported_cost_write: Option<f64>,
    pub(crate) reported_cost_total: Option<f64>,
    pub(crate) estimated_cost_in: Option<f64>,
    pub(crate) estimated_cost_out: Option<f64>,
    pub(crate) estimated_cost_read: Option<f64>,
    pub(crate) estimated_cost_write: Option<f64>,
    pub(crate) tool_call_starts: u64,
    pub(crate) usage_tx_count: u32,
    pub(crate) unknown_usage_tx_count: u32,
    pub(crate) acp_step_proxy: AcpStepProxy,
}

impl Default for RunTiming {
    fn default() -> Self {
        Self {
            wall_start: None,
            wall_end: None,
            counters: RunCounters::default(),
            agent_retry_backoff: Duration::ZERO,
            implement: Duration::ZERO,
            implement_display_name: "implement",
            ledger_cursor: Ledger::default(),
            tx_costs: Vec::new(),
            unknown_tx_count: 0,
            token_cost_rates: crate::config::malvin_config_file::TokenCostRates::default(),
            cost_policy: CostPolicy::EstimateFromRates,
            reported_cost_in: None,
            reported_cost_out: None,
            reported_cost_read: None,
            reported_cost_write: None,
            reported_cost_total: None,
            estimated_cost_in: None,
            estimated_cost_out: None,
            estimated_cost_read: None,
            estimated_cost_write: None,
            tool_call_starts: 0,
            usage_tx_count: 0,
            unknown_usage_tx_count: 0,
            acp_step_proxy: AcpStepProxy::Idle,
        }
    }
}

impl RunTiming {
    pub const fn add_tool_call_wall(&mut self, kind: ToolKind, d: Duration) {
        self.counters.tool_walls.add(kind, d);
    }
}

impl RunTiming {
    #[must_use]
    pub fn new_arc() -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self::default()))
    }

    pub const fn mark_wall_start(&mut self, at: Instant) {
        self.wall_start = Some(at);
    }

    pub const fn mark_wall_end(&mut self, at: Instant) {
        self.wall_end = Some(at);
    }

    pub const fn add_llm_phase(&mut self, phase: TimingPhase, d: Duration) {
        let TimingPhase::Implement = phase;
        self.counters.llm_wait = self.counters.llm_wait.saturating_add(d);
        self.implement = self.implement.saturating_add(d);
    }

    pub const fn add_agent_retry_backoff(&mut self, d: Duration) {
        self.agent_retry_backoff = self.agent_retry_backoff.saturating_add(d);
    }

    pub const fn set_implement_display_name(&mut self, label: &'static str) {
        self.implement_display_name = label;
    }

    pub(crate) fn wall_duration(&self) -> Option<Duration> {
        match (self.wall_start, self.wall_end) {
            (Some(a), Some(b)) => Some(b.saturating_duration_since(a)),
            _ => None,
        }
    }

    #[must_use]
    pub fn elapsed_so_far(&self) -> Duration {
        self.wall_start.map_or(Duration::ZERO, |start| {
            Instant::now().saturating_duration_since(start)
        })
    }
}
