use oxrdf::{NamedNode, Term};
use oxttl::TurtleParser;
use trellis::{Language, TextMode, emit};

#[test]
fn real_sources_match_retained_graphs_and_identity_vectors() {
    for (lang, ext, label, snapshot) in [
        (
            Language::TypeScript,
            "ts",
            "typescript",
            "47e65c0b5c85944332ae266a0ee91683bb81c966bc24b661cfd158e8e0c7a3f7",
        ),
        (
            Language::Go,
            "go",
            "go",
            "e2f091bf13bc4bad9f0806c279031eb6151023e0881a9d2bc232eee2d4715530",
        ),
    ] {
        let source = std::fs::read(format!(
            "docs/reference/ontology-linter-examples/example.{ext}"
        ))
        .unwrap();
        let uri = format!("urn:example:loan.{ext}");
        let mut output = Vec::new();
        emit(&source, &uri, lang, TextMode::All, &mut output).unwrap();
        let actual: std::collections::HashSet<_> = TurtleParser::new()
            .for_slice(&output)
            .map(Result::unwrap)
            .collect();
        let expected_bytes = std::fs::read(format!(
            "docs/reference/ontology-linter-examples/{label}.all.ttl"
        ))
        .unwrap();
        let expected: std::collections::HashSet<_> = TurtleParser::new()
            .for_slice(&expected_bytes)
            .map(Result::unwrap)
            .collect();
        assert_eq!(actual, expected);
        let root = NamedNode::new(format!("urn:source-rdf:sha256:{snapshot}:node:root")).unwrap();
        assert!(actual.iter().any(|t| t.subject == root.clone().into()
            && t.object == Term::NamedNode(NamedNode::new(&uri).unwrap())));
        let mut repeat = Vec::new();
        emit(&source, &uri, lang, TextMode::All, &mut repeat).unwrap();
        assert_eq!(output, repeat);
        assert!(String::from_utf8(output).unwrap().contains("ast:"));
    }
}
