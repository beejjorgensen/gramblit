//! Reading inputs and choosing their format. See `docs/cli.md` § Input.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use gramblit_core::{InputFormat, ResolvedConfig};

use crate::cli::InputArg;

/// The built-in `[input.extensions]` map (`docs/cli.md` § Input).
pub(crate) const EXTENSIONS: &[(&str, &str)] = &[
    ("md", "markdown"),
    ("markdown", "markdown"),
    ("mdown", "markdown"),
    ("mkd", "markdown"),
    ("tex", "latex"),
    ("latex", "latex"),
    ("ltx", "latex"),
    ("sty", "latex"),
    ("cls", "latex"),
    ("html", "html"),
    ("htm", "html"),
    ("xhtml", "html"),
];

/// The format name for an input under `-f`: explicit, else by extension (config first,
/// then the built-in map), else `[input] default_format`, else `text`.
pub(crate) fn format_name(arg: InputArg, name: &str, cfg: &ResolvedConfig) -> String {
    let explicit = match arg {
        InputArg::Auto => None,
        InputArg::Text => Some("text"),
        InputArg::Markdown => Some("markdown"),
        InputArg::Latex => Some("latex"),
        InputArg::Html => Some("html"),
    };
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let by_ext = ext.as_deref().and_then(|e| {
        cfg.extension_format(e)
            .or_else(|| EXTENSIONS.iter().find(|(x, _)| *x == e).map(|(_, f)| *f))
    });
    explicit
        .or(by_ext)
        .map(str::to_owned)
        .or_else(|| cfg.last(|s| s.default_format.clone()).map(|(f, _)| f))
        .unwrap_or_else(|| "text".to_owned())
}

/// The filter for a format name (one that config parsing has already checked).
pub(crate) fn filter(name: &str) -> InputFormat {
    match name {
        "markdown" => InputFormat::Markdown,
        "latex" => InputFormat::Latex,
        "html" => InputFormat::Html,
        _ => InputFormat::Text,
    }
}

/// The text of a file, or of stdin for `-`. Errors are messages for people.
pub(crate) fn read_input(path: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    let read = if path == "-" {
        io::stdin().lock().read_to_end(&mut bytes).map(|_| ())
    } else {
        fs::read(path).map(|b| bytes = b)
    };
    read.map_err(|e| e.to_string())?;
    String::from_utf8(bytes)
        .map_err(|e| format!("not valid UTF-8 (at byte {})", e.utf8_error().valid_up_to()))
}
