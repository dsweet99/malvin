use std::future::Future;

use crate::cli::CliError;
use crate::cli::request_argv::TaggedRequest;

const LABEL_CHARS: usize = 80;

pub(crate) async fn run_every_request<F, Fut>(
    jobs: Vec<TaggedRequest>,
    mut run: F,
) -> Result<(), CliError>
where
    F: FnMut(TaggedRequest) -> Fut,
    Fut: Future<Output = Result<(), CliError>>,
{
    let total = jobs.len();
    let mut failed: Vec<(usize, String, CliError)> = Vec::new();
    for (index, job) in jobs.into_iter().enumerate() {
        let label = request_label(&job.text);
        if let Err(error) = run(job).await {
            failed.push((index + 1, label, error));
        }
    }
    if total > 1 {
        for (number, label, _) in &failed {
            malvin::output::print_log_error(&format!(
                "REQUEST {number} of {total} failed: {label}"
            ));
        }
    }
    failed
        .into_iter()
        .next()
        .map_or(Ok(()), |(_, _, error)| Err(error))
}

fn request_label(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    if line.chars().count() > LABEL_CHARS {
        let short: String = line.chars().take(LABEL_CHARS).collect();
        format!("{short}...")
    } else {
        line.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{request_label, run_every_request};
    use crate::cli::CliError;
    use crate::cli::request_argv::tag_requests;

    #[tokio::test]
    async fn a_failed_request_does_not_skip_the_ones_after_it() {
        let jobs = tag_requests(&["plan.md".into(), "b.md".into(), "c.md".into()]);
        let mut ran = Vec::new();
        let result = run_every_request(jobs, |job| {
            ran.push(job.text.clone());
            let fail = job.text != "c.md";
            async move {
                if fail {
                    Err(CliError::from(format!("{} failed", job.text)))
                } else {
                    Ok(())
                }
            }
        })
        .await;
        assert_eq!(ran, ["plan.md", "b.md", "c.md"]);
        assert_eq!(result, Err(CliError::from("plan.md failed")));
    }

    #[tokio::test]
    async fn all_requests_succeeding_is_ok() {
        let jobs = tag_requests(&["a".into(), "b".into()]);
        assert_eq!(run_every_request(jobs, |_| async { Ok(()) }).await, Ok(()));
    }

    #[test]
    fn request_label_is_the_first_line_shortened() {
        assert_eq!(request_label("  fix it\nmore"), "fix it");
        assert_eq!(
            request_label(&"x".repeat(90)),
            format!("{}...", "x".repeat(80))
        );
    }
}
