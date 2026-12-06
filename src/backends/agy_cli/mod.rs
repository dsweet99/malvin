pub(crate) use super::agy_cli_auth as auth;
pub use super::agy_cli_discover as discover;
pub(crate) use super::agy_cli_map_event as map_event;
pub use super::agy_cli_models_list as models_list;
pub(crate) use super::agy_cli_session as session;
pub(crate) use super::agy_cli_session_spawn as session_spawn;
#[cfg(test)]
use super::agy_cli_session_turn as session_turn;

#[cfg(test)]
#[path = "map_event_tests.rs"]
mod map_event_tests;

pub use auth::ensure_agy_authenticated;
pub(crate) use session::AgySession;
pub(crate) use session_spawn::agy_spawn_session as spawn_session;
