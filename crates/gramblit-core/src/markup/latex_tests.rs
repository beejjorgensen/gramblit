use super::*;
use crate::diagnostic::Span;
use crate::directives::Command;
use crate::markup::PLACEHOLDER;

fn prose(src: &str) -> String {
    filter(src, &LatexCommands::bundled()).text
}

#[test]
fn preamble_commands_math_and_references_are_removed() {
    let src = "\\documentclass{article}\n\\usepackage{x}\n\\title{Not body}\n\\begin{document}\n\
               \\section{Intro}\nWe use \\emph{very} fast code~\\cite{knuth}, see $x^2$.\\label{s}\n\
               \\end{document}\nafter\n";
    let p = prose(src);
    assert_eq!(
        p,
        format!("Intro\n\nWe use very fast code {PLACEHOLDER}, see {PLACEHOLDER}.\n")
    );
}

#[test]
fn escapes_accents_and_quotes_decode_but_map_to_their_source() {
    let src = "Caf\\'e costs 5\\% and ``tea'' --- \\ldots\n";
    let p = filter(src, &LatexCommands::bundled());
    assert_eq!(p.text, "Café costs 5% and “tea” --- …\n");
    assert_eq!(p.map.to_source(3..5), Span::new(3, 6));
    let pct = p.text.find('%').unwrap();
    assert_eq!(p.map.to_source(pct..pct + 1), Span::new(14, 16));
}

#[test]
fn environments_lists_and_verbatim() {
    let src = "\\begin{itemize}\n\\item One thing.\n\\item Two.\n\\end{itemize}\n\
               \\begin{verbatim}\na apple\n\\end{verbatim}\n\
               Then \\begin{equation}x=1\\end{equation} holds.\n\
               \\begin{tabular}{ll}\nA & B\\\\\n\\end{tabular}\n";
    let p = prose(src);
    assert!(
        !p.contains("apple") && !p.contains("x=1") && !p.contains("ll"),
        "{p:?}"
    );
    assert!(p.contains("One thing.\n\nTwo."), "{p:?}");
    assert!(p.contains(&format!("Then {PLACEHOLDER} holds.")), "{p:?}");
}

#[test]
fn comments_are_removed_and_read_for_directives() {
    let src = "One. % a note\n% gramblit-disable-next-line a-an\nA apple.\n";
    let p = filter(src, &LatexCommands::bundled());
    assert_eq!(p.text, "One. \nA apple.\n");
    assert_eq!(p.directives.len(), 1);
    assert_eq!(
        (p.directives[0].command, p.directives[0].at),
        (Command::DisableNextLine, 14)
    );
}

#[test]
fn unknown_commands_keep_their_group_or_become_placeholders() {
    let p = prose("\\mycmd{kept words} and \\foo here, \\href{http://x}{link text}.\n");
    assert_eq!(
        p,
        format!("kept words and {PLACEHOLDER} here, link text.\n")
    );
    let mut cmds = LatexCommands::bundled();
    cmds.extend(&LatexCommands {
        skip: ["mycmd".to_owned()].into(),
        ..LatexCommands::default()
    });
    assert_eq!(filter("\\mycmd{gone} ok\n", &cmds).text, "ok\n");
}
