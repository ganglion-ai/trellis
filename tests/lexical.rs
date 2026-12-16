use oxrdf::{Literal, NamedNode, Term};
use oxttl::TurtleParser;
use trellis::{AST, Language, RDF, TextMode, XSD, emit};

#[test]
fn atomic_string_field_lexemes_survive_without_coercing_computed_keys() {
    let mut bytes = Vec::new();
    emit(
        br#"const obj = {"hello\nworld": 1, [other + value]: 2};"#,
        "urn:test:fields",
        Language::TypeScript,
        TextMode::None,
        &mut bytes,
    )
    .unwrap();
    let graph: Vec<_> = TurtleParser::new()
        .for_slice(&bytes)
        .map(Result::unwrap)
        .collect();
    let key =
        "https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/typescript/key";
    let keys: Vec<_> = graph
        .iter()
        .filter(|t| t.predicate.as_str() == key)
        .collect();
    assert_eq!(keys.len(), 1);
    assert_eq!(
        keys[0].object,
        Literal::new_simple_literal(r#""hello\nworld""#).into()
    );
    assert!(graph.iter().any(|t| t.subject == keys[0].subject
        && t.predicate.as_str() == format!("{}field_key", key.trim_end_matches("key"))));
}

#[test]
fn unsupported_values_are_reported_without_fabrication() {
    for (language, source) in [
        (
            Language::TypeScript,
            r#"const s = "\ud800"; const t = `hello ${name}`;"#,
        ),
        (Language::Go, "package p\nvar s = \"\\xff\"\n"),
        (Language::Go, "package p\nvar s = \"\\'\"\n"),
    ] {
        let mut bytes = Vec::new();
        let report = emit(
            source.as_bytes(),
            "urn:test:unsupported",
            language,
            TextMode::None,
            &mut bytes,
        )
        .unwrap();
        assert!(!report.warnings.is_empty());
        let graph: Vec<_> = TurtleParser::new()
            .for_slice(&bytes)
            .map(Result::unwrap)
            .collect();
        assert!(
            !graph
                .iter()
                .any(|t| t.predicate.as_str() == format!("{RDF}value"))
        );
    }
}

#[test]
fn ordinary_string_values_survive_every_text_mode() {
    for (language, source, values) in [
        (
            Language::TypeScript,
            "const s = \"a\u{2028}b\u{2029}c\";",
            vec!["a\u{2028}b\u{2029}c"],
        ),
        (
            Language::TypeScript,
            r#"const name = 'hello\nworld'; const empty = ""; const u = "\uD83D\uDE00\u{1f680}\x21"; const q = '\'\\';"#,
            vec!["hello\nworld", "", "😀🚀!", "'\\"],
        ),
        (Language::Go, "package p\nvar s = \"a\rb\"\n", vec!["a\rb"]),
        (
            Language::Go,
            "package p\nimport \"fmt\"\nvar a = \"hello\\nworld\"\nvar b = \"\"\nvar c = `raw\r\ntext`\nvar d = \"\\xf0\\x9f\\x98\\x80\\u03bb\\U0001f680\\141\"\n",
            vec!["fmt", "hello\nworld", "", "raw\ntext", "😀λ🚀a"],
        ),
    ] {
        let mut invariant = None;
        for mode in [TextMode::All, TextMode::Leaves, TextMode::None] {
            let mut bytes = Vec::new();
            emit(
                source.as_bytes(),
                "urn:test:lexical",
                language,
                mode,
                &mut bytes,
            )
            .unwrap();
            let graph: std::collections::HashSet<_> = TurtleParser::new()
                .for_slice(&bytes)
                .map(Result::unwrap)
                .collect();
            let predicate = NamedNode::new(format!("{RDF}value")).unwrap();
            let actual: Vec<_> = graph.iter().filter(|t| t.predicate == predicate).collect();
            assert_eq!(actual.len(), values.len(), "{source}");
            for value in &values {
                assert!(
                    actual.iter().any(|t| t.object
                        == Term::Literal(Literal::new_typed_literal(
                            *value,
                            NamedNode::new(format!("{XSD}string")).unwrap()
                        ))),
                    "missing {value:?}"
                );
            }
            for t in actual {
                assert_eq!(
                    graph
                        .iter()
                        .filter(|other| other.subject == t.subject && other.predicate == predicate)
                        .count(),
                    1
                );
            }
            let nontext: std::collections::HashSet<_> = graph
                .iter()
                .filter(|t| t.predicate.as_str() != format!("{AST}text"))
                .cloned()
                .collect();
            if let Some(previous) = &invariant {
                assert_eq!(previous, &nontext);
            }
            invariant = Some(nontext);
            if matches!(mode, TextMode::None) {
                assert!(
                    !graph
                        .iter()
                        .any(|t| t.predicate.as_str() == format!("{AST}text"))
                );
            }
        }
    }
}
