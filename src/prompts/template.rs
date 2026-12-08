use std::collections::HashMap;

#[allow(clippy::implicit_hasher)]
#[must_use]
pub fn render_template(prompt_text: &str, context: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(prompt_text.len());
    let mut rest = prompt_text;
    while let Some(open) = rest.find("{{") {
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("}}") else {
            break;
        };
        let raw = &after_open[..close];
        let value = is_spaced_brace_placeholder_inner(raw)
            .then(|| context.get(raw.trim()))
            .flatten();
        if let Some(value) = value {
            out.push_str(&rest[..open]);
            out.push_str(value);
            rest = &after_open[close + 2..];
        } else {
            out.push_str(&rest[..open + 2]);
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn is_spaced_brace_placeholder_inner(raw: &str) -> bool {
    let key = raw.trim();
    raw.starts_with(' ')
        && raw.ends_with(' ')
        && !key.is_empty()
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[must_use]
pub fn unresolved_template_placeholders(
    template: &str,
    context: &HashMap<String, String>,
) -> Vec<String> {
    unresolved_spaced_brace_placeholders(template)
        .into_iter()
        .filter(|placeholder| {
            let key = placeholder
                .trim_start_matches("{{")
                .trim_end_matches("}}")
                .trim();
            !context.contains_key(key)
        })
        .collect()
}

#[must_use]
pub fn unresolved_spaced_brace_placeholders(text: &str) -> Vec<String> {
    let mut unresolved = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = text[search_from..].find("{{") {
        let open = search_from + rel;
        let after_open = open + 2;
        let Some(close_rel) = text[after_open..].find("}}") else {
            break;
        };
        let close = after_open + close_rel;
        let raw = &text[after_open..close];
        if is_spaced_brace_placeholder_inner(raw) {
            unresolved.push(format!("{{{{{raw}}}}}"));
        }
        search_from = close + 2;
    }
    unresolved
}

#[must_use]
pub fn malformed_brace_placeholders(text: &str) -> Vec<String> {
    let mut bad = Vec::new();
    let mut search_from = 0usize;
    while let Some(rel) = text[search_from..].find("{{") {
        let open = search_from + rel;
        let after_open = open + 2;
        let Some(close_rel) = text[after_open..].find("}}") else {
            bad.push(text[open..].to_string());
            break;
        };
        let close = after_open + close_rel;
        let raw = &text[after_open..close];
        if !is_spaced_brace_placeholder_inner(raw) {
            bad.push(format!("{{{{{raw}}}}}"));
        }
        search_from = close + 2;
    }
    bad
}

#[cfg(test)]
mod template_kiss {
    #[test]
    fn unresolved_template_placeholders_detects_missing_context_keys_and_malformed_brace_placeholders_rejects_unspaced_key()
     {
        {
            let mut ctx = std::collections::HashMap::new();
            ctx.insert("present".to_string(), "v".to_string());
            assert_eq!(
                super::unresolved_template_placeholders("x {{ present }} y {{ missing }} z", &ctx),
                vec!["{{ missing }}".to_string()]
            );
        }
        {
            let _ = crate::prompts::render_header;
            let _ = super::is_spaced_brace_placeholder_inner;
            let bad = super::malformed_brace_placeholders("x {{plan_path}} y");
            assert_eq!(bad.len(), 1);
        }
    }
    #[test]
    fn malformed_brace_placeholders_accepts_spaced_key_and_render_template_replaces_brace_keys() {
        {
            let bad = super::malformed_brace_placeholders("x {{ plan_path }} y");
            assert!(bad.is_empty());
        }
        {
            let mut ctx = std::collections::HashMap::new();
            ctx.insert("name".to_string(), "world".to_string());
            let out = super::render_template("Hello {{ name }}", &ctx);
            assert_eq!(out, "Hello world");
        }
    }

    #[test]
    fn unresolved_spaced_brace_placeholders_detects_only_spaced_keys() {
        assert_eq!(
            super::unresolved_spaced_brace_placeholders("x {{ y }} z"),
            vec!["{{ y }}".to_string()]
        );
        assert!(super::unresolved_spaced_brace_placeholders("x {{…}} z").is_empty());
    }

    #[test]
    fn render_template_fills_only_brace_placeholders_and_leaves_dollar_text_alone() {
        let mut ctx = std::collections::HashMap::new();
        ctx.insert("exp_log".to_string(), "/runs/x/exp.md".to_string());
        ctx.insert("plan_path".to_string(), "/runs/x/plan.md".to_string());
        let cases = [
            ("Backup: {{ exp_log }}_old", "Backup: /runs/x/exp.md_old"),
            ("Shell PID is $$ here.", "Shell PID is $$ here."),
            ("Literal $plan_path in prose", "Literal $plan_path in prose"),
            ("Cost {{ plan_path }}$$", "Cost /runs/x/plan.md$$"),
            (
                "Math $x^2$ and {{ missing }} stay",
                "Math $x^2$ and {{ missing }} stay",
            ),
            (
                "{{ plan_path }}{{ exp_log }}",
                "/runs/x/plan.md/runs/x/exp.md",
            ),
            ("unclosed {{ plan_path", "unclosed {{ plan_path"),
        ];
        for (template, want) in cases {
            assert_eq!(super::render_template(template, &ctx), want, "{template}");
        }
    }

    #[test]
    fn render_template_does_not_expand_placeholders_inside_values() {
        let mut ctx = std::collections::HashMap::new();
        ctx.insert("a".to_string(), "{{ b }} $b".to_string());
        ctx.insert("b".to_string(), "B".to_string());
        assert_eq!(super::render_template("{{ a }}", &ctx), "{{ b }} $b");
    }
}
