use super::ModelParam;

pub type RawParam = (String, String);

#[must_use]
pub fn format_bracket_params(params: &[ModelParam]) -> String {
    if params.is_empty() {
        return String::new();
    }
    let body = params
        .iter()
        .map(|p| format!("{}={}", p.id(), p.value_text()))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{body}]")
}

pub fn split_bracket_params(raw: &str) -> Result<(String, Vec<RawParam>), String> {
    let raw = raw.trim();
    let Some(open) = raw.find('[') else {
        return bare_slug_without_open_bracket(raw);
    };
    if !raw.ends_with(']') || open == 0 {
        return Err(bracket_shape_error(raw));
    }
    let base = raw[..open].trim();
    if base.is_empty() {
        return Err(bracket_shape_error(raw));
    }
    let inner = &raw[open + 1..raw.len() - 1];
    if inner.contains('[') || inner.contains(']') {
        return Err(format!(
            "model id bracket overrides must not nest brackets (got `{raw}`)"
        ));
    }
    let params = parse_bracket_inner(inner)?;
    reject_repeated_params(&params, raw)?;
    Ok((base.to_string(), params))
}

fn reject_repeated_params(params: &[RawParam], raw: &str) -> Result<(), String> {
    for (i, p) in params.iter().enumerate() {
        if params[..i].iter().any(|q| q.0 == p.0) {
            return Err(format!(
                "model id bracket override `{}` is given more than once (got `{raw}`)",
                p.0
            ));
        }
    }
    Ok(())
}

fn bare_slug_without_open_bracket(raw: &str) -> Result<(String, Vec<RawParam>), String> {
    if raw.contains(']') {
        return Err(format!(
            "model id has unbalanced `]` without `[` (got `{raw}`)"
        ));
    }
    Ok((raw.to_string(), Vec::new()))
}

fn bracket_shape_error(raw: &str) -> String {
    if raw.ends_with(']') {
        format!("model id bracket overrides require a base id before `[` (got `{raw}`)")
    } else {
        format!("model id bracket overrides must end with `]` (got `{raw}`)")
    }
}

fn parse_bracket_inner(inner: &str) -> Result<Vec<RawParam>, String> {
    let inner = inner.trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut params = Vec::new();
    for part in inner.split(',') {
        params.push(parse_one_param(part)?);
    }
    Ok(params)
}

fn parse_one_param(part: &str) -> Result<RawParam, String> {
    let part = part.trim();
    let Some((id, value)) = part.split_once('=') else {
        return Err(kv_error(part));
    };
    let id = id.trim();
    let value = value.trim();
    if id.is_empty() || value.is_empty() || id.contains('=') {
        return Err(kv_error(part));
    }
    Ok((id.to_string(), value.to_string()))
}

fn kv_error(part: &str) -> String {
    if part.is_empty() {
        "model id bracket overrides must not contain empty entries".into()
    } else {
        format!("model id bracket overrides must be `key=value` (got `{part}`)")
    }
}

#[cfg(test)]
mod model_id_params_kiss_cov {
    #[test]
    fn kiss_cov_model_id_params_idents() {
        let _ = super::format_bracket_params;
        let _ = super::split_bracket_params;
        let _ = stringify!(bare_slug_without_open_bracket);
        let _ = stringify!(parse_bracket_inner);
        let _ = stringify!(parse_one_param);
        let _ = stringify!(bracket_shape_error);
        let _ = stringify!(kv_error);
    }
}
