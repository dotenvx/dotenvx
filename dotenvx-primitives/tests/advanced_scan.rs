use dotenvx_primitives::{scan, ScanOptions};

#[test]
fn scan_handles_empty_colon_and_dotted_assignments() {
    let result = scan(
        "EMPTY=\nCOLON: value\nD.O.T=value\nDASH-KEY=ok",
        &Default::default(),
    );

    assert_eq!(result.parsed["EMPTY"], vec![""]);
    assert_eq!(result.parsed["COLON"], vec!["value"]);
    assert_eq!(result.parsed["D.O.T"], vec!["value"]);
    assert_eq!(result.parsed["DASH-KEY"], vec!["ok"]);
}

#[test]
fn scan_keeps_hashes_inside_quotes_and_extracts_comments_outside() {
    let result = scan(
        "QUOTED=\"#tag\" # comment\nSINGLE='#tag'\nPLAIN=value#comment",
        &Default::default(),
    );

    assert_eq!(result.parsed["QUOTED"], vec!["#tag"]);
    assert_eq!(result.comments["QUOTED"], vec![Some("comment".to_owned())]);
    assert_eq!(result.parsed["SINGLE"], vec!["#tag"]);
    assert_eq!(result.comments["SINGLE"], vec![None]);
    assert_eq!(result.parsed["PLAIN"], vec!["value"]);
    assert_eq!(result.comments["PLAIN"], vec![Some("comment".to_owned())]);
}

#[test]
fn scan_preserves_multiline_values_for_all_quote_styles() {
    let result = scan(
        "SINGLE='one\ntwo'\nDOUBLE=\"three\nfour\"\nBACKTICK=`five\nsix`",
        &Default::default(),
    );

    assert_eq!(result.parsed["SINGLE"], vec!["one\ntwo"]);
    assert_eq!(result.parsed["DOUBLE"], vec!["three\nfour"]);
    assert_eq!(result.parsed["BACKTICK"], vec!["five\nsix"]);
}

#[test]
fn scan_exclusion_wins_over_inclusion() {
    let result = scan(
        "SECRET_TOKEN=abc\nSECRET_KEY=def\nPUBLIC=yes",
        &ScanOptions {
            include_keys: vec!["SECRET_*".to_owned(), "PUBLIC".to_owned()],
            exclude_keys: vec!["SECRET_KEY".to_owned()],
        },
    );

    assert_eq!(result.parsed["SECRET_TOKEN"], vec!["abc"]);
    assert_eq!(result.parsed["PUBLIC"], vec!["yes"]);
    assert!(!result.parsed.contains_key("SECRET_KEY"));
}
