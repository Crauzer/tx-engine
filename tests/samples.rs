//! Runs each sample in `tests/samples/<name>/` through the whole pipeline and
//! compares the output with `expected.csv`. Row order is not significant.

use std::{fs, path::Path};

fn check(sample: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/samples")
        .join(sample);
    let input = fs::File::open(dir.join("input.csv")).unwrap();
    let expected = fs::read_to_string(dir.join("expected.csv")).unwrap();

    let mut output = Vec::new();
    tx_engine::run(input, &mut output, |_| {}).unwrap();
    let output = String::from_utf8(output).unwrap();

    assert_eq!(
        sorted_rows(&output),
        sorted_rows(&expected),
        "sample {sample}"
    );
}

/// Header first, then data rows in sorted order.
fn sorted_rows(csv: &str) -> Vec<&str> {
    let mut lines = csv.lines();
    let header = lines.next();
    let mut rows: Vec<&str> = lines.collect();
    rows.sort_unstable();
    header.into_iter().chain(rows).collect()
}

#[test]
fn spec_example() {
    check("spec_example");
}

#[test]
fn dispute_lifecycle() {
    check("dispute_lifecycle");
}

#[test]
fn partner_errors_are_ignored() {
    check("partner_errors");
}

#[test]
fn chargeback_after_withdrawal() {
    check("chargeback_after_withdrawal");
}

#[test]
fn malformed_rows_are_skipped() {
    check("malformed_rows");
}
