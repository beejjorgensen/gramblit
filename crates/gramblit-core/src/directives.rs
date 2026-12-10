//! Inline directives (see `docs/config.md` § Inline directives): parsing the command that a
//! markup filter found, and deciding which diagnostics they suppress.

use crate::diagnostic::{Category, Diagnostic, Span};
use crate::lines::LineIndex;
use crate::rules::Rule;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    Disable,
    Enable,
    DisableLine,
    DisableNextLine,
}

/// A directive found by a markup filter. `at` is its source offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Directive {
    pub(crate) command: Command,
    /// Rule ids or categories; empty means every rule.
    pub(crate) names: Vec<String>,
    pub(crate) at: usize,
}

/// A problem with a directive that doesn't stop checking, such as an unknown id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub span: Span,
    pub message: String,
}

/// Parses `disable a, b` style text: a command word, then ids separated by commas or spaces.
/// `body` is what follows `gramblit-` in a comment, or `gramblit:` on a plain-text line.
pub(crate) fn parse(body: &str, at: usize) -> Option<Directive> {
    let body = body.trim();
    let (word, rest) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
    let command = match word {
        "disable" => Command::Disable,
        "enable" => Command::Enable,
        "disable-line" => Command::DisableLine,
        "disable-next-line" => Command::DisableNextLine,
        _ => return None,
    };
    let names = rest
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .collect();
    Some(Directive { command, names, at })
}

/// The rules each directive names, resolved against `rules`, plus warnings for unknown names.
pub(crate) struct Resolved {
    directives: Vec<(Command, Option<Vec<usize>>, usize)>,
    pub(crate) warnings: Vec<Warning>,
}

pub(crate) fn resolve(directives: &[Directive], rules: &[Rule]) -> Resolved {
    let mut warnings = Vec::new();
    let mut out = Vec::new();
    for d in directives {
        let targets = (!d.names.is_empty()).then(|| {
            let mut idx = Vec::new();
            for name in &d.names {
                let found: Vec<usize> = match Category::parse(name) {
                    Some(cat) => (0..rules.len())
                        .filter(|&i| rules[i].info.category == cat)
                        .collect(),
                    None => rules
                        .iter()
                        .position(|r| r.info.id == *name)
                        .into_iter()
                        .collect(),
                };
                if found.is_empty() && Category::parse(name).is_none() {
                    warnings.push(Warning {
                        span: Span::new(d.at, d.at),
                        message: format!("unknown rule or category \"{name}\" in directive"),
                    });
                }
                idx.extend(found);
            }
            idx
        });
        out.push((d.command, targets, d.at));
    }
    Resolved {
        directives: out,
        warnings,
    }
}

impl Resolved {
    /// Whether any `enable` directive names rule `i`, so it must run even if it's off.
    pub(crate) fn enables(&self, i: usize) -> bool {
        self.directives
            .iter()
            .any(|(c, t, _)| *c == Command::Enable && t.as_ref().is_some_and(|t| t.contains(&i)))
    }

    /// Drops the diagnostics the directives turn off. `on(i)` is rule `i`'s state with no
    /// directives; `enable` without ids goes back to it.
    pub(crate) fn filter(
        &self,
        src: &str,
        rules: &[Rule],
        on: &dyn Fn(usize) -> bool,
        diags: &mut Vec<Diagnostic>,
    ) {
        if self.directives.is_empty() {
            return;
        }
        let lines = LineIndex::new(src);
        let line_of = |offset: usize| lines.position(src, offset).0;
        let next_nonblank = |line: usize| {
            (line + 1..=lines.line_count()).find(|&n| !lines.line_text(src, n).trim().is_empty())
        };
        let covers = |t: &Option<Vec<usize>>, i: usize| t.as_ref().is_none_or(|t| t.contains(&i));
        diags.retain(|d| {
            let Some(i) = rules.iter().position(|r| r.info.id == d.rule) else {
                return true;
            };
            let start = d.span.start;
            let mut state = on(i);
            for (command, targets, at) in &self.directives {
                if !covers(targets, i) {
                    continue;
                }
                match command {
                    Command::Disable if *at <= start => state = false,
                    Command::Enable if *at <= start => state = targets.is_some() || on(i),
                    Command::DisableLine if line_of(*at) == line_of(start) => return false,
                    Command::DisableNextLine
                        if next_nonblank(line_of(*at)) == Some(line_of(start)) =>
                    {
                        return false;
                    }
                    _ => {}
                }
            }
            state
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands_and_id_lists() {
        let d = parse(" disable passive-voice, wordiness style ", 4).unwrap();
        assert_eq!(d.command, Command::Disable);
        assert_eq!(d.names, ["passive-voice", "wordiness", "style"]);
        assert_eq!(d.at, 4);
        assert_eq!(parse("enable", 0).unwrap().names, Vec::<String>::new());
        assert_eq!(
            parse("disable-next-line a-an", 0).unwrap().command,
            Command::DisableNextLine
        );
        assert!(parse("disabled a-an", 0).is_none());
        assert!(parse("", 0).is_none());
    }
}
