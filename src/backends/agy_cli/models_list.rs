use std::process::Command;

use crate::config::agy_model_caps::{
    parse_agy_model_caps, write_agy_model_caps,
};

const ERROR_CHARS: usize = 240;

pub fn list_agy_display_models() -> Result<Vec<(String, String)>, String> {
    let caps = fetch_agy_model_caps()?;
    let _ = write_agy_model_caps(&caps);
    Ok(caps
        .iter()
        .map(crate::config::agy_model_caps::AgyModelCaps::display_row)
        .collect())
}

pub fn refresh_agy_models() -> Result<(), String> {
    let caps = fetch_agy_model_caps()?;
    write_agy_model_caps(&caps)
}

fn fetch_agy_model_caps() -> Result<Vec<crate::config::agy_model_caps::AgyModelCaps>, String> {
    let bin = super::agy_cli::discover::resolve_agy_bin()?;
    let mut cmd = Command::new(bin);
    cmd.arg("models").stdin(std::process::Stdio::null());
    let output = crate::command_output_timeout::command_output_with_timeout(
        cmd,
        crate::backends::model_list_timeout::model_list_timeout(
            crate::config::model_id::ModelBackend::Agy,
        ),
        "agy models",
    )?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "agy models failed: {}",
            err.trim().chars().take(ERROR_CHARS).collect::<String>()
        ));
    }
    let caps = parse_agy_model_caps(&String::from_utf8_lossy(&output.stdout));
    if caps.is_empty() {
        return Err("agy models returned no models".into());
    }
    Ok(caps)
}
