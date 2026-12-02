use std::io::Read;
use std::process::{Child, ExitStatus, Output};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

const READ_CHUNK_BYTES: usize = 8192;

#[derive(Clone, Copy)]
enum Stream {
    Stdout,
    Stderr,
}

type Chunk = (Stream, std::io::Result<Vec<u8>>);

pub struct PipedFailure {
    pub message: String,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl PipedFailure {
    #[must_use]
    pub const fn bare(message: String) -> Self {
        Self {
            message,
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    }
}

pub(crate) struct PipeCollector {
    rx: Receiver<Chunk>,
    open: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    read_error: Option<String>,
}

impl PipeCollector {
    pub(crate) fn start(child: &mut Child, label: &str) -> Result<Self, String> {
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("{label}: missing stdout pipe"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| format!("{label}: missing stderr pipe"))?;
        let (tx, rx) = mpsc::channel();
        spawn_reader(stdout, Stream::Stdout, tx.clone());
        spawn_reader(stderr, Stream::Stderr, tx);
        Ok(Self {
            rx,
            open: true,
            stdout: Vec::new(),
            stderr: Vec::new(),
            read_error: None,
        })
    }

    pub(crate) fn pump(&mut self, wait: Duration) {
        if !self.open {
            thread::sleep(wait);
            return;
        }
        match self.rx.recv_timeout(wait) {
            Ok(chunk) => self.absorb(chunk),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => self.open = false,
        }
    }

    pub(crate) fn drain_until(&mut self, deadline: Instant) {
        while self.open {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            self.pump(left);
        }
    }

    pub(crate) fn failure(self, message: String) -> PipedFailure {
        PipedFailure {
            message,
            stdout: self.stdout,
            stderr: self.stderr,
        }
    }

    pub(crate) fn finish(self, status: ExitStatus, label: &str) -> Result<Output, PipedFailure> {
        if let Some(err) = self.read_error.clone() {
            return Err(self.failure(format!("{label}: {err}")));
        }
        Ok(Output {
            status,
            stdout: self.stdout,
            stderr: self.stderr,
        })
    }

    fn absorb(&mut self, (stream, chunk): Chunk) {
        let name = match stream {
            Stream::Stdout => "stdout",
            Stream::Stderr => "stderr",
        };
        match (chunk, stream) {
            (Ok(bytes), Stream::Stdout) => self.stdout.extend_from_slice(&bytes),
            (Ok(bytes), Stream::Stderr) => self.stderr.extend_from_slice(&bytes),
            (Err(e), _) => self.read_error = Some(format!("failed reading {name}: {e}")),
        }
    }
}

fn spawn_reader(mut pipe: impl Read + Send + 'static, stream: Stream, tx: Sender<Chunk>) {
    thread::spawn(move || {
        let mut buf = vec![0_u8; READ_CHUNK_BYTES];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => {
                    if tx.send((stream, Ok(buf[..n].to_vec()))).is_err() {
                        return;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => {
                    let _ = tx.send((stream, Err(e)));
                    return;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn spawn_sh(script: &str) -> Child {
        Command::new("sh")
            .arg("-c")
            .arg(script)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn sh")
    }

    #[test]
    fn collects_both_streams_until_both_pipes_close() {
        let mut child = spawn_sh("printf out; printf err >&2");
        let mut pipes = PipeCollector::start(&mut child, "t").expect("pipes");
        let status = child.wait().expect("wait");
        pipes.drain_until(Instant::now() + Duration::from_secs(3));
        let output = pipes.finish(status, "t").ok().expect("output");
        assert_eq!(output.stdout, b"out");
        assert_eq!(output.stderr, b"err");
    }

    #[test]
    fn drain_stops_at_the_deadline_when_a_descendant_holds_the_pipe() {
        let mut child = spawn_sh("printf early; sleep 3 &");
        let mut pipes = PipeCollector::start(&mut child, "t").expect("pipes");
        let _ = child.wait();
        let started = Instant::now();
        pipes.drain_until(Instant::now() + Duration::from_millis(200));
        assert!(started.elapsed() < Duration::from_secs(1));
        let failure = pipes.failure("stopped".into());
        assert_eq!(failure.stdout, b"early");
        assert!(PipedFailure::bare("m".into()).stderr.is_empty());
    }
}
