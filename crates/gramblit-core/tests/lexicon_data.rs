//! Checks on the generated lexicon (`data/en/lexicon.txt`, built by `tools/lexicon/`).

use std::collections::{HashMap, HashSet};

/// word -> every tag on any of its lines
fn tags() -> HashMap<String, HashSet<String>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/en/lexicon.txt");
    let mut out: HashMap<String, HashSet<String>> = HashMap::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let mut f = line.split('\t');
        let (word, _lemma, ts) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
        out.entry(word.to_owned())
            .or_default()
            .extend(ts.split(',').map(String::from));
    }
    out
}

/// A comparative isn't inflected again: no "drierer" from "drier".
#[test]
fn no_comparative_of_a_comparative() {
    let tags = tags();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/en/lexicon.txt");
    let mut bad = Vec::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if let [word, lemma, ts] = f[..]
            && word != lemma
            && ts.split(',').any(|t| t == "JJR" || t == "JJS")
            && tags
                .get(lemma)
                .is_some_and(|l| l.contains("JJR") || l.contains("JJS"))
        {
            bad.push(word.to_owned());
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
