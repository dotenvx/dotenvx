use dotenvx_primitives::{scan, upsert, ScanOptions};

#[test]
fn upsert_normalizes_assignment_spacing_but_preserves_prefix_style() {
    let mut source = [
        "HELLO=World",
        "SPACER= World",
        "SPACEL =World",
        "SPACEB = World",
        "SINGLE='World'",
        "DOUBLE=\"World\"",
        "BACKTICK=`World`",
        "export EXPORTED=World",
        "  PADDED=World",
    ]
    .join("\n");

    for key in [
        "HELLO", "SPACER", "SPACEL", "SPACEB", "SINGLE", "DOUBLE", "BACKTICK", "EXPORTED", "PADDED",
    ] {
        source = upsert(&source, key, &["Moon"]).unwrap();
    }

    assert_eq!(
        source,
        [
            "HELLO=Moon",
            "SPACER=Moon",
            "SPACEL=Moon",
            "SPACEB=Moon",
            "SINGLE='Moon'",
            "DOUBLE=\"Moon\"",
            "BACKTICK=`Moon`",
            "export EXPORTED=Moon",
            "  PADDED=Moon",
        ]
        .join("\n")
    );
}

#[test]
fn upsert_preserves_each_multiline_quote_style() {
    let source = [
        "SINGLE='one",
        "two'",
        "DOUBLE=\"three",
        "four\"",
        "BACKTICK=`five",
        "six`",
    ]
    .join("\n");
    let mut result = upsert(&source, "SINGLE", &["new\nsingle"]).unwrap();
    result = upsert(&result, "DOUBLE", &["new\ndouble"]).unwrap();
    result = upsert(&result, "BACKTICK", &["new\nbacktick"]).unwrap();

    assert_eq!(
        result,
        [
            "SINGLE='new",
            "single'",
            "DOUBLE=\"new",
            "double\"",
            "BACKTICK=`new",
            "backtick`",
        ]
        .join("\n")
    );
}

#[test]
fn upsert_preserves_intentional_blank_lines_after_empty_values() {
    assert_eq!(
        upsert("EMPTY=\n\nNEXT=value", "EMPTY", &["moon"]).unwrap(),
        "EMPTY=moon\n\nNEXT=value"
    );
}

#[test]
fn upsert_handles_comments_hashtags_quotes_and_dotted_keys() {
    let source = [
        "COMMENT=hello # old",
        "HASHTAG=\"hello #tag\"",
        "QUOTE=\"'\"",
        "QUOTE2='\"'",
        "D.O.T.S=value",
    ]
    .join("\n");
    let mut result = upsert(&source, "COMMENT", &["moon"]).unwrap();
    result = upsert(&result, "HASHTAG", &["moon #tag"]).unwrap();
    result = upsert(&result, "QUOTE", &["\""]).unwrap();
    result = upsert(&result, "QUOTE2", &["'"]).unwrap();
    result = upsert(&result, "D.O.T.S", &["moon"]).unwrap();

    let parsed = scan(&result, &ScanOptions::default()).parsed;
    assert_eq!(parsed["COMMENT"], vec!["moon"]);
    assert_eq!(parsed["HASHTAG"], vec!["moon #tag"]);
    assert_eq!(parsed["QUOTE"], vec!["\""]);
    assert_eq!(parsed["QUOTE2"], vec!["'"]);
    assert_eq!(parsed["D.O.T.S"], vec!["moon"]);
}

#[test]
fn upsert_reuses_one_replacement_for_every_duplicate() {
    assert_eq!(
        upsert("HELLO=one\nHELLO=two\nHELLO=three", "HELLO", &["same"]).unwrap(),
        "HELLO=same\nHELLO=same\nHELLO=same"
    );
}
