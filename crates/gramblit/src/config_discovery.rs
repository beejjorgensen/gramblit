//! Finding and reading config files: `$CONF`, `.gramblit.toml`, `[project]` globs, and the
//! `GRAMBLIT_*` environment variables. See `docs/config.md` § Files and locations.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gramblit_core::Settings;

/// A file's display name and text.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub(crate) name: String,
    pub(crate) text: String,
}

/// The user-level files. Every one is optional.
#[derive(Debug, Default)]
pub(crate) struct UserFiles {
    pub(crate) config: Option<Source>,
    pub(crate) rules: Vec<Source>,
    pub(crate) lexicon: Option<Source>,
    pub(crate) dictionary: Option<Source>,
    pub(crate) abbreviations: Option<Source>,
}

/// `$XDG_CONFIG_HOME/gramblit`, or `~/.config/gramblit`.
fn conf_dir() -> Option<PathBuf> {
    let xdg = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty());
    let base = xdg.map(PathBuf::from).or_else(|| {
        env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|h| Path::new(&h).join(".config"))
    })?;
    Some(base.join("gramblit"))
}

/// Reads the user files. `config` replaces `$CONF/config.toml` and must exist;
/// `skip_conf` ignores `$CONF` entirely. Errors are `path: error: message` lines.
pub(crate) fn user_files(config: Option<&Path>, skip_conf: bool) -> Result<UserFiles, Vec<String>> {
    let mut files = UserFiles::default();
    let mut errors = Vec::new();
    let mut keep = |r: Result<Option<Source>, String>| {
        r.unwrap_or_else(|e| {
            errors.push(e);
            None
        })
    };
    let conf = conf_dir().filter(|_| !skip_conf);
    files.config = match (config, &conf) {
        (Some(path), _) => keep(read_required(path).map(Some)),
        (None, Some(dir)) => keep(read_optional(&dir.join("config.toml"))),
        (None, None) => None,
    };
    if let Some(dir) = &conf {
        files.lexicon = keep(read_optional(&dir.join("lexicon.txt")));
        files.dictionary = keep(read_optional(&dir.join("dictionary.txt")));
        files.abbreviations = keep(read_optional(&dir.join("abbreviations.txt")));
        match sorted_dir(&dir.join("rules.d"), "toml") {
            Ok(paths) => files.rules.extend(
                paths
                    .iter()
                    .filter_map(|p| keep(read_required(p).map(Some))),
            ),
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(files)
    } else {
        Err(errors)
    }
}

/// A word-list path from a config layer: `~/` is the home directory, and a relative path
/// is relative to the config file's directory (or the current one, for the command line).
pub(crate) fn dictionary_path(path: &str, source: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = env::var_os("HOME")
    {
        return Path::new(&home).join(rest);
    }
    let p = Path::new(path);
    let base = Path::new(source)
        .parent()
        .filter(|_| Path::new(source).is_file());
    match base {
        Some(dir) if p.is_relative() => dir.join(p),
        _ => p.to_path_buf(),
    }
}

/// The nearest `.gramblit.toml` in `start` or a parent directory.
pub(crate) fn find_project(start: &Path) -> Option<PathBuf> {
    let start = fs::canonicalize(start).ok()?;
    start
        .ancestors()
        .map(|d| d.join(".gramblit.toml"))
        .find(|p| p.is_file())
}

/// The directory to start the project search from, for an input path (`-` is stdin).
pub(crate) fn start_dir(path: &str) -> PathBuf {
    let parent = Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty());
    match parent {
        Some(p) if path != "-" => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// The `GRAMBLIT_*` variables as a config layer.
pub(crate) fn env_settings() -> Result<Settings, String> {
    let var = |name: &str| env::var(name).ok().filter(|v| !v.is_empty());
    let checked = |name: &str, allowed: &[&str]| match var(name) {
        Some(v) if !allowed.contains(&v.as_str()) => Err(format!(
            "{name}={v}: expected one of {}",
            allowed.join(", ")
        )),
        v => Ok(v),
    };
    Ok(Settings {
        profile: var("GRAMBLIT_PROFILE"),
        format: checked("GRAMBLIT_FORMAT", &["human", "gnu", "json", "jsonl"])?,
        spell_backend: checked(
            "GRAMBLIT_SPELL_BACKEND",
            &["auto", "hunspell", "aspell", "none"],
        )?,
        spell_lang: var("GRAMBLIT_LANG"),
        ..Settings::default()
    })
}

pub(crate) fn read_required(path: &Path) -> Result<Source, String> {
    read_optional(path)?.ok_or_else(|| format!("{}: error: file not found", path.display()))
}

/// A missing file is `None`; any other read problem is an error.
pub(crate) fn read_optional(path: &Path) -> Result<Option<Source>, String> {
    let name = path.display().to_string();
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(|text| {
                Some(Source {
                    name: name.clone(),
                    text,
                })
            })
            .map_err(|_| format!("{name}: error: not valid UTF-8")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{name}: error: {e}")),
    }
}

/// Files in `dir` with extension `ext`, in lexical order. A missing directory is empty.
fn sorted_dir(dir: &Path, ext: &str) -> Result<Vec<PathBuf>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: error: {e}", dir.display())),
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == ext))
        .collect();
    paths.sort();
    Ok(paths)
}

/// Expands `pattern` (relative to `base`) where any `/`-separated part may use `*` and `?`.
/// Matches come back sorted; a pattern without wildcards names one path, which may not exist.
pub(crate) fn glob(base: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut found = vec![base.to_path_buf()];
    for part in pattern.split('/').filter(|p| !p.is_empty() && *p != ".") {
        let mut next = Vec::new();
        for dir in &found {
            if !part.contains(['*', '?']) {
                next.push(dir.join(part));
                continue;
            }
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            let mut names: Vec<String> = entries
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| wildcard(part, n) && !n.starts_with('.'))
                .collect();
            names.sort();
            next.extend(names.into_iter().map(|n| dir.join(n)));
        }
        found = next;
    }
    found
}

fn wildcard(pattern: &str, name: &str) -> bool {
    fn go(p: &[char], n: &[char]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some(('*', rest)) => (0..=n.len()).any(|i| go(rest, &n[i..])),
            Some(('?', rest)) => !n.is_empty() && go(rest, &n[1..]),
            Some((c, rest)) => n.first() == Some(c) && go(rest, &n[1..]),
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    go(&p, &n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards() {
        assert!(wildcard("*.toml", "a.toml"));
        assert!(wildcard("r?les-*.toml", "rules-x.toml"));
        assert!(!wildcard("*.toml", "a.txt"));
        assert!(wildcard("exact", "exact"));
    }

    #[test]
    fn glob_expands_wildcard_parts_in_order() {
        let dir = std::env::temp_dir().join(format!("gramblit-glob-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("r/sub")).unwrap();
        for f in ["r/b.toml", "r/a.toml", "r/c.txt", "r/sub/d.toml"] {
            fs::write(dir.join(f), "").unwrap();
        }
        let names = |pat: &str| -> Vec<String> {
            glob(&dir, pat)
                .iter()
                .map(|p| p.strip_prefix(&dir).unwrap().display().to_string())
                .collect()
        };
        assert_eq!(names("r/*.toml"), ["r/a.toml", "r/b.toml"]);
        assert_eq!(names("*/s*/*.toml"), ["r/sub/d.toml"]);
        assert_eq!(names("r/missing.toml"), ["r/missing.toml"]);
    }

    #[test]
    fn start_dir_of_inputs() {
        assert_eq!(start_dir("-"), PathBuf::from("."));
        assert_eq!(start_dir("essay.txt"), PathBuf::from("."));
        assert_eq!(start_dir("docs/a.md"), PathBuf::from("docs"));
    }
}
