mod bind;
mod env;
mod identity;
mod lifecycle;
mod linger;
mod request;
mod reset;
mod run_done;
mod send;
mod trace;

pub use env::{HERDR_ENV_VARS, strip_herdr_env};
pub use lifecycle::{
    notify_reclaim, notify_run_end, notify_run_start, notify_summary_ready, notify_working,
};
pub use linger::run_worker as run_linger_worker;
pub use reset::reset_to_not_working;
pub use run_done::notify_run_done;

#[cfg(test)]
pub(crate) use lifecycle::{
    reset_session_for_test, session_active_for_test, session_has_binding_for_test,
};

#[cfg(test)]
#[path = "lifecycle_io_support.rs"]
pub(crate) mod lifecycle_io_support;

#[cfg(test)]
#[path = "lifecycle_io_tests.rs"]
mod lifecycle_io_tests;
