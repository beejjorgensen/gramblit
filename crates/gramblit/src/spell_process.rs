//! The hunspell/aspell child process behind `SpellChecker`, speaking the ispell `-a`
//! protocol. See `docs/spelling.md`. The process starts on first use.

use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use gramblit_core::{Misspelling, SpellChecker};

/// Starts the backend the first time a line needs checking.
pub(crate) struct LazySpeller {
    backend: String,
    lang: String,
    state: State,
}

enum State {
    Idle,
    Running(Process),
    Failed,
}

struct Process {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl LazySpeller {
    /// `backend` is `auto`, `hunspell`, or `aspell` (`none` means don't make one).
    pub(crate) fn new(backend: &str, lang: &str) -> Self {
        Self {
            backend: backend.to_owned(),
            lang: lang.to_owned(),
            state: State::Idle,
        }
    }

    fn start(&self) -> Result<Process, String> {
        let program = match self.backend.as_str() {
            "auto" => ["hunspell", "aspell"]
                .into_iter()
                .find(|p| on_path(p).is_some())
                .ok_or("no hunspell or aspell found on PATH")?,
            "hunspell" => "hunspell",
            _ => "aspell",
        };
        let path = on_path(program).ok_or_else(|| format!("{program} not found on PATH"))?;
        let lang = &self.lang;
        let args: Vec<String> = if program == "hunspell" {
            vec![
                "-a".into(),
                "-i".into(),
                "utf-8".into(),
                "-d".into(),
                lang.clone(),
            ]
        } else {
            vec![
                "-a".into(),
                format!("--lang={lang}"),
                "--encoding=utf-8".into(),
            ]
        };
        let mut child = Command::new(path)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{program}: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let mut stdout = BufReader::new(child.stdout.take().ok_or("no stdout")?);
        let mut banner = String::new();
        if stdout.read_line(&mut banner).map_err(|e| e.to_string())? == 0 {
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_string(&mut err);
            }
            let _ = child.wait();
            let why = err
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("it exited at startup");
            return Err(format!("{program}: {}", why.trim()));
        }
        let mut p = Process {
            child,
            stdin,
            stdout,
        };
        // Terse mode: only misspellings are reported.
        writeln!(p.stdin, "!").map_err(|e| format!("{program}: {e}"))?;
        Ok(p)
    }
}

impl SpellChecker for LazySpeller {
    fn check_line(&mut self, line: &str) -> Result<Vec<Misspelling>, String> {
        if let State::Idle = self.state {
            match self.start() {
                Ok(p) => self.state = State::Running(p),
                Err(e) => {
                    self.state = State::Failed;
                    return Err(e);
                }
            }
        }
        let State::Running(p) = &mut self.state else {
            return Ok(Vec::new());
        };
        match p.check(line) {
            Ok(m) => Ok(m),
            Err(e) => {
                self.state = State::Failed;
                Err(e)
            }
        }
    }
}

impl Process {
    fn check(&mut self, line: &str) -> Result<Vec<Misspelling>, String> {
        let io = |e: std::io::Error| format!("spell checker: {e}");
        writeln!(self.stdin, "^{line}").map_err(io)?;
        self.stdin.flush().map_err(io)?;
        let mut out = Vec::new();
        loop {
            let mut reply = String::new();
            if self.stdout.read_line(&mut reply).map_err(io)? == 0 {
                return Err("spell checker: the process exited".into());
            }
            let reply = reply.trim_end_matches(['\n', '\r']);
            if reply.is_empty() {
                return Ok(out);
            }
            if let Some(m) = parse(reply) {
                out.push(m);
            }
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `& word count offset: s1, s2` or `# word offset`. Offsets drop 1 for the `^` prefix.
fn parse(reply: &str) -> Option<Misspelling> {
    let (head, suggestions) = match reply.split_once(": ") {
        Some((h, s)) if reply.starts_with('&') => (h, s.split(", ").map(str::to_owned).collect()),
        _ => (reply, Vec::new()),
    };
    let mut parts = head.split(' ');
    let (kind, word) = (parts.next()?, parts.next()?);
    let offset: usize = match kind {
        "&" => parts.nth(1)?.parse().ok()?,
        "#" => parts.next()?.parse().ok()?,
        _ => return None,
    };
    Some(Misspelling {
        offset: offset.saturating_sub(1),
        word: word.to_owned(),
        suggestions,
    })
}

fn on_path(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|d| d.join(program))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_replies() {
        assert_eq!(
            parse("& asleeep 2 13: asleep, asleep's").unwrap(),
            Misspelling {
                offset: 12,
                word: "asleeep".into(),
                suggestions: vec!["asleep".into(), "asleep's".into()]
            }
        );
        assert_eq!(
            parse("# zxqv 5").unwrap(),
            Misspelling {
                offset: 4,
                word: "zxqv".into(),
                suggestions: vec![]
            }
        );
        assert!(parse("*").is_none());
    }

    #[test]
    fn checks_lines_with_a_real_backend_when_one_is_installed() {
        if on_path("hunspell").is_none() && on_path("aspell").is_none() {
            return;
        }
        let mut s = LazySpeller::new("auto", "en_US");
        let found = match s.check_line("The cat was asleeep on the mat.") {
            Ok(m) => m,
            Err(e) if e.contains("dictionary") || e.contains("No word lists") => return,
            Err(e) => panic!("{e}"),
        };
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].word.as_str(), found[0].offset), ("asleeep", 12));
        assert!(found[0].suggestions.iter().any(|s| s == "asleep"));
        assert!(s.check_line("Nothing wrong here.").unwrap().is_empty());
    }
}
