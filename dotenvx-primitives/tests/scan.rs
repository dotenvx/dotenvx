use dotenvx_primitives::{scan, ScanOptions};

#[test]
fn scans_quotes_comments_exports_and_duplicates() {
    let result = scan(
        "BASIC=basic\nexport QUOTED=\"quoted value\"\nSINGLE='single value'\nINLINE=inline # comment\nHELLO=first\nHELLO=second",
        &Default::default(),
    );

    assert_eq!(result.parsed["BASIC"], vec!["basic"]);
    assert_eq!(result.parsed["QUOTED"], vec!["quoted value"]);
    assert_eq!(result.parsed["SINGLE"], vec!["single value"]);
    assert_eq!(result.parsed["INLINE"], vec!["inline"]);
    assert_eq!(result.comments["INLINE"], vec![Some("comment".to_owned())]);
    assert_eq!(result.parsed["HELLO"], vec!["first", "second"]);
}

#[test]
fn handles_line_endings_and_quote_specific_escapes() {
    let endings = scan("A=one\r\nB=two\rC=three", &Default::default());
    assert_eq!(endings.parsed["A"], vec!["one"]);
    assert_eq!(endings.parsed["B"], vec!["two"]);
    assert_eq!(endings.parsed["C"], vec!["three"]);

    let quotes = scan(
        "DOUBLE=\"one\\ntwo\"\nSINGLE='one\\ntwo'\nQUOTE='Let\\'s go!'",
        &Default::default(),
    );
    assert_eq!(quotes.parsed["DOUBLE"], vec!["one\ntwo"]);
    assert_eq!(quotes.parsed["SINGLE"], vec![r"one\ntwo"]);
    assert_eq!(quotes.parsed["QUOTE"], vec!["Let's go!"]);
}

#[test]
fn filters_with_include_and_exclude_globs() {
    let options = ScanOptions {
        include_keys: vec!["HELLO*".to_owned(), "OTHER".to_owned()],
        exclude_keys: vec!["HELLO2".to_owned()],
    };
    let result = scan(
        "HELLO=World\nHELLO=Moon\nHELLO2=Sun\nOTHER=Sky\nSECRET=nope",
        &options,
    );

    assert_eq!(result.parsed["HELLO"], vec!["World", "Moon"]);
    assert_eq!(result.parsed["OTHER"], vec!["Sky"]);
    assert!(!result.parsed.contains_key("HELLO2"));
    assert!(!result.parsed.contains_key("SECRET"));
}

#[test]
fn scanned_and_legacy_parsed_contain_the_same_results() {
    for source in ["", "TOKEN=first\nTOKEN=second # comment"] {
        let result = scan(source, &Default::default());
        assert_eq!(result.scanned, result.parsed);
    }
    let result = scan(
        "TOKEN=first\nTOKEN=second\nOTHER=hidden",
        &ScanOptions {
            include_keys: vec!["TOKEN".into()],
            exclude_keys: vec![],
        },
    );
    assert_eq!(result.scanned["TOKEN"], vec!["first", "second"]);
    assert_eq!(result.scanned, result.parsed);
    assert!(!result.scanned.contains_key("OTHER"));
}
