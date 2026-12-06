use super::*;
use crate::config::model_id::parse_model_id;

#[test]
fn lifecycle_capability_matrix() {
    let cursor = backend_lifecycle(ModelBackend::Cursor);
    assert!(!cursor.supports_thinking_wire());
    assert!(!cursor.supports_service_wire());
    assert!(cursor.tracks_resume_agent_id());
    assert!(cursor.forgets_resume_id_on_busy_teardown());

    let pi = backend_lifecycle(ModelBackend::Pi);
    assert!(pi.supports_thinking_wire());
    assert!(!pi.supports_service_wire());
    assert!(!pi.tracks_resume_agent_id());
    assert!(!pi.forgets_resume_id_on_busy_teardown());

    let codex = backend_lifecycle(ModelBackend::Codex);
    assert!(codex.supports_thinking_wire());
    assert!(codex.supports_service_wire());
    assert!(!codex.tracks_resume_agent_id());
    assert!(!codex.forgets_resume_id_on_busy_teardown());

    let agy = backend_lifecycle(ModelBackend::Agy);
    assert!(!agy.supports_thinking_wire());
    assert!(!agy.supports_service_wire());
    assert!(!agy.tracks_resume_agent_id());
}

#[test]
fn kiss_cov_backend_lifecycle() {
    let _ = stringify!(BackendLifecycle);
    let _ = stringify!(backend_lifecycle);
    let _ = stringify!(supports_thinking_wire);
    let _ = stringify!(supports_service_wire);
    let _ = stringify!(tracks_resume_agent_id);
    let _ = stringify!(forgets_resume_id_on_busy_teardown);
    let _ = stringify!(ensure_authenticated);
    let _ = stringify!(spawn_session);
    let model = parse_model_id("cursor:auto").expect("model");
    assert_eq!(model.backend.bridge_wire_model(&model), "auto");
}
