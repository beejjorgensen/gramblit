//! The rule ids in `docs/rule-catalog.md` are exactly the bundled ones, with matching
//! category, severity, and default state (see `docs/architecture.md` § Testing).

use std::collections::BTreeMap;

use gramblit_core::RuleSetBuilder;

/// Catalog rules that aren't bundled yet, with the stage that adds them.
const PENDING: &[(&str, &str)] = &[("spelling", "stage 11: spelling backend")];

type Row = (String, String, bool);

/// `id → (category, severity, on by default)` from the catalog's two tables.
fn catalog() -> BTreeMap<String, Row> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/rule-catalog.md");
    let text = std::fs::read_to_string(path).unwrap();
    let mut rows = BTreeMap::new();
    let mut on = None;
    for line in text.lines() {
        if line.starts_with("## On by default") {
            on = Some(true);
        } else if line.starts_with("## Off by default") {
            on = Some(false);
        } else if line.starts_with("## ") {
            on = None;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if let (Some(on), [_, id, category, severity, ..]) = (on, &cells[..])
            && let Some(id) = id.strip_prefix('`').and_then(|s| s.strip_suffix('`'))
        {
            rows.insert(
                id.to_owned(),
                (category.to_string(), severity.to_string(), on),
            );
        }
    }
    rows
}

#[test]
fn catalog_matches_bundled_rules() {
    let mut want = catalog();
    for (id, _) in PENDING {
        assert!(
            want.remove(*id).is_some(),
            "{id} is pending but not in the catalog"
        );
    }
    let got: BTreeMap<String, Row> = RuleSetBuilder::bundled()
        .build()
        .infos()
        .map(|r| {
            (
                r.id.clone(),
                (r.category.to_string(), r.severity.to_string(), r.enabled),
            )
        })
        .collect();
    assert_eq!(got, want);
}
