//! Supervision for external UCI chess-engine processes.

use chess_protocol::{Command, Message, ParseError, parse_message};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command as ProcessCommand, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};

#[derive(Debug)]
pub enum EngineError {
    Io(std::io::Error),
    Exited(Option<i32>),
    Timeout(&'static str),
    OutputClosed,
    Malformed(ParseError),
    UnexpectedMessage(Box<Message>),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "engine I/O error: {error}"),
            Self::Exited(code) => write!(f, "engine exited unexpectedly (status: {code:?})"),
            Self::Timeout(stage) => write!(f, "engine timed out during {stage}"),
            Self::OutputClosed => f.write_str("engine stdout closed"),
            Self::Malformed(error) => write!(f, "malformed engine response: {error}"),
            Self::UnexpectedMessage(message) => {
                write!(f, "unexpected engine response: {message:?}")
            }
        }
    }
}

impl std::error::Error for EngineError {}

impl From<std::io::Error> for EngineError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

pub struct EngineProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: Receiver<String>,
    stderr: Receiver<String>,
    identity: EngineIdentity,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EngineIdentity {
    pub name: Option<String>,
    pub author: Option<String>,
}

impl EngineProcess {
    /// Spawn an engine and complete both UCI handshakes before returning.
    ///
    /// # Errors
    /// Returns an error if spawning, either handshake, or engine output fails.
    pub fn launch<I, S>(program: &str, args: I, timeout: Duration) -> Result<Self, EngineError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        let mut child = ProcessCommand::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take().ok_or(EngineError::OutputClosed)?;
        let stdout_pipe = child.stdout.take().ok_or(EngineError::OutputClosed)?;
        let stderr_pipe = child.stderr.take().ok_or(EngineError::OutputClosed)?;
        let (out_tx, stdout) = mpsc::channel();
        let (err_tx, stderr) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout_pipe).lines() {
                match line {
                    Ok(line) => {
                        if out_tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        thread::spawn(move || {
            for line in BufReader::new(stderr_pipe).lines() {
                match line {
                    Ok(line) => {
                        if err_tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        let mut engine = Self {
            child,
            stdin,
            stdout,
            stderr,
            identity: EngineIdentity::default(),
        };
        engine.send(&Command::Uci)?;
        engine.handshake_uci(timeout)?;
        engine.send(&Command::IsReady)?;
        engine.wait_for_ready(timeout)?;
        Ok(engine)
    }

    #[must_use]
    pub fn identity(&self) -> &EngineIdentity {
        &self.identity
    }

    /// Send one UCI command to the engine.
    ///
    /// # Errors
    /// Returns an error if writing to the engine stdin fails.
    pub fn send(&mut self, command: &Command) -> Result<(), EngineError> {
        writeln!(self.stdin, "{command}")?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Read and parse one engine response within the supplied timeout.
    ///
    /// # Errors
    /// Returns an error on timeout, process exit, I/O failure, or malformed output.
    pub fn read_message(&mut self, timeout: Duration) -> Result<Message, EngineError> {
        let line = self.receive_line(timeout, "reading engine output")?;
        parse_message(&line).map_err(EngineError::Malformed)
    }

    #[must_use]
    pub fn try_stderr(&self) -> Option<String> {
        self.stderr.try_recv().ok()
    }

    /// Check whether the engine process has exited.
    ///
    /// # Errors
    /// Returns an error if the operating system cannot inspect the child process.
    pub fn try_wait(&mut self) -> Result<Option<std::process::ExitStatus>, EngineError> {
        self.child.try_wait().map_err(EngineError::Io)
    }

    /// Ask the engine to quit, then force termination if it exceeds the timeout.
    ///
    /// # Errors
    /// Returns an error if writing the quit command or process management fails.
    pub fn terminate(&mut self, timeout: Duration) -> Result<(), EngineError> {
        self.send(&Command::Quit)?;
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if let Some(status) = self.child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(EngineError::Exited(status.code()))
                };
            }
            if std::time::Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        self.child.kill()?;
        self.child.wait()?;
        Ok(())
    }

    fn handshake_uci(&mut self, timeout: Duration) -> Result<(), EngineError> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let message = self.read_until(deadline, "UCI handshake")?;
            match message {
                Message::UciOk => return Ok(()),
                Message::IdName(name) => self.identity.name = Some(name),
                Message::IdAuthor(author) => self.identity.author = Some(author),
                Message::Option(_) | Message::Unknown(_) => {}
                other => return Err(EngineError::UnexpectedMessage(Box::new(other))),
            }
        }
    }

    fn wait_for_ready(&mut self, timeout: Duration) -> Result<(), EngineError> {
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if self.read_until(deadline, "readiness check")? == Message::ReadyOk {
                return Ok(());
            }
        }
    }

    fn read_until(
        &mut self,
        deadline: std::time::Instant,
        stage: &'static str,
    ) -> Result<Message, EngineError> {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err(EngineError::Timeout(stage));
        }
        let line = self.receive_line(remaining, stage)?;
        parse_message(&line).map_err(EngineError::Malformed)
    }

    fn receive_line(
        &mut self,
        timeout: Duration,
        stage: &'static str,
    ) -> Result<String, EngineError> {
        match self.stdout.recv_timeout(timeout) {
            Ok(line) => Ok(line),
            Err(RecvTimeoutError::Timeout) => {
                if let Some(status) = self.child.try_wait()? {
                    Err(EngineError::Exited(status.code()))
                } else {
                    Err(EngineError::Timeout(stage))
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                let status = self.child.try_wait()?.and_then(|s| s.code());
                Err(if status.is_some() {
                    EngineError::Exited(status)
                } else {
                    EngineError::OutputClosed
                })
            }
        }
    }
}

impl Drop for EngineProcess {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(script: &str, timeout: Duration) -> Result<EngineProcess, EngineError> {
        EngineProcess::launch("sh", ["-c", script], timeout)
    }

    #[test]
    fn performs_handshake_and_captures_identity() {
        let mut engine = fake("while read line; do case $line in uci) echo 'id name Fake Engine'; echo 'id author Nightjar'; echo uciok;; isready) echo readyok;; quit) exit 0;; esac; done", Duration::from_secs(1)).unwrap();
        assert_eq!(engine.identity().name.as_deref(), Some("Fake Engine"));
        assert_eq!(engine.identity().author.as_deref(), Some("Nightjar"));
        engine.terminate(Duration::from_secs(1)).unwrap();
    }

    #[test]
    fn reports_handshake_timeout() {
        let error = fake("sleep 2", Duration::from_millis(30)).err().unwrap();
        assert!(matches!(error, EngineError::Timeout("UCI handshake")));
    }

    #[test]
    fn reports_malformed_handshake_output() {
        let error = fake(
            "while read line; do [ \"$line\" = uci ] && { echo 'bestmove ???'; sleep 1; }; done",
            Duration::from_secs(1),
        )
        .err()
        .unwrap();
        assert!(matches!(error, EngineError::Malformed(_)));
    }

    #[test]
    fn detects_engine_exit_during_handshake() {
        let error = fake("echo readyok; exit 7", Duration::from_secs(1))
            .err()
            .unwrap();
        assert!(matches!(
            error,
            EngineError::Exited(Some(7)) | EngineError::UnexpectedMessage(_)
        ));
    }

    #[test]
    fn captures_stderr_separately() {
        let mut engine = fake("while read line; do case $line in uci) echo 'id name stderr-test'; echo uciok;; isready) echo diagnostic >&2; echo readyok;; quit) exit 0;; esac; done", Duration::from_secs(1)).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        let diagnostic = loop {
            if let Some(line) = engine.try_stderr() {
                break line;
            }
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(diagnostic, "diagnostic");
        engine.terminate(Duration::from_secs(1)).unwrap();
    }
}
