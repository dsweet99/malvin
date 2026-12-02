use super::render_on_emit;

/// Runs the rendered template the way `dm_on_emit_run` does and returns its stdout.
fn run(template: &str, body: &str, attachment: &str) -> String {
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg(render_on_emit(template))
        .arg("malvin-dm")
        .arg(body)
        .arg(attachment)
        .output()
        .expect("sh");
    assert!(
        out.status.success(),
        "{template}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("utf8")
}

fn hostile_body(marker: &std::path::Path) -> String {
    let m = marker.display();
    format!(
        "it's \"q\" $(touch {m}) `touch {m}` back\\slash; touch {m}\ntouch {m} (paren) ) | & < > '{{attachment}}' end"
    )
}

#[test]
fn the_body_reaches_the_command_as_one_argument_whatever_its_quoting_context() {
    let tmp = tempfile::tempdir().expect("tmp");
    let marker = tmp.path().join("PWNED");
    let body = hostile_body(&marker);
    let one = format!("[{body}]");
    let cases: Vec<(&str, String)> = vec![
        ("printf '[%s]' {body}", one.clone()),
        ("printf '[%s]' '{body}'", one.clone()),
        ("printf '[%s]' \"{body}\"", one.clone()),
        ("printf '[%s]' \"DM: {body}\"", format!("[DM: {body}]")),
        ("printf '[%s]' 'x {body} y'", format!("[x {body} y]")),
        ("printf '[%s]' \"$(printf '%s' {body})\"", one.clone()),
        ("printf '[%s]' \"$(printf \"%s\" {body})\"", one.clone()),
        ("x=`printf '%s' {body}`; printf '[%s]' \"$x\"", one.clone()),
        ("printf '[%s]' \"`printf '%s' {body}`\"", one.clone()),
        ("printf '%s|' don\\'t {body}", format!("don't|{body}|")),
        ("printf '[%s]' \"a\\\"b\" {body}", format!("[a\"b]{one}")),
        ("printf '[%s]' \"$((1 + 1))\" {body}", format!("[2]{one}")),
        (
            "printf '[%s]' {body} {attachment}",
            format!("{one}[a report.pdf]"),
        ),
        ("printf '[%s]' '{attachment}'", "[a report.pdf]".to_string()),
    ];
    for (template, want) in cases {
        assert_eq!(run(template, &body, "a report.pdf"), want, "{template}");
    }
    assert!(!marker.exists(), "DM text was executed as shell commands");
}

#[test]
fn the_rendered_script_never_contains_the_message_text() {
    for template in [
        "jq -cn --arg t {body} '{text: $t}'",
        "printf \"%s\\n\" \"$(jq -cn --arg t {body} '{text: $t}')\"",
        "send '{attachment}' \"{body}\"",
    ] {
        let rendered = render_on_emit(template);
        assert!(!rendered.contains("{body}"), "{rendered}");
        assert!(!rendered.contains("{attachment}"), "{rendered}");
        assert!(rendered.contains("${"), "{rendered}");
    }
    assert_eq!(render_on_emit("echo {body}"), "echo \"${1}\"");
    assert_eq!(render_on_emit("echo \"x {body}\""), "echo \"x ${1}\"");
    assert_eq!(render_on_emit("echo 'x {body}'"), "echo 'x '\"${1}\"''");
    assert_eq!(render_on_emit("cat"), "cat");
}
