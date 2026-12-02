#[test]
fn default_router_prompt_skeletons_keep_template_keys() {
    for name in [
        "header.md",
        "router_a.md",
        "router_a_2.md",
        "router_b.md",
        "router_b_satisfy.md",
        "router_b_done_note.md",
        "router_c.md",
        "router_summarize.md",
    ] {
        let body = malvin::prompts::default_file(name)
            .unwrap_or_else(|| panic!("missing default prompt {name}"));
        assert!(!body.trim().is_empty(), "{name} must stay embedded");
    }
    assert!(
        malvin::prompts::default_file("router_a_audit.md").is_some(),
        "router_a_audit.md must stay embedded"
    );
    let router_a = malvin::prompts::default_file("router_a.md").expect("router_a");
    assert!(
        router_a.contains("{{ code_extra }}") && router_a.contains("{{ user_request_path }}"),
        "router_a must keep the keys the router fills"
    );
    let router_b = malvin::prompts::default_file("router_b.md").expect("router_b");
    assert!(
        router_b.contains("{{ satisfy_line }}") && router_b.contains("{{ done_note }}"),
        "router_b must keep the keys the router fills"
    );
    header_embeds_generated_advice_list();
}

fn header_embeds_generated_advice_list() {
    let header = malvin::prompts::default_file("header.md").expect("header");
    assert!(
        header.contains("{{ malvin_advice }}"),
        "header.md must keep the generated advice list key"
    );
}
