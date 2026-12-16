use oxrdf::{Literal, NamedNode, Term, Triple};
use oxttl::TurtleParser;
use std::collections::{HashMap, HashSet};
use trellis::{AST, DCTERMS, Language, RDF, TextMode, emit};

fn nn(value: &str) -> NamedNode {
    NamedNode::new(value).unwrap()
}
fn objects<'a>(graph: &'a HashSet<Triple>, s: &str, p: &str) -> Vec<&'a Term> {
    graph
        .iter()
        .filter(|t| t.subject == nn(s).into() && t.predicate.as_str() == p)
        .map(|t| &t.object)
        .collect()
}

fn collect<'a>(
    n: tree_sitter::Node<'a>,
    path: String,
    out: &mut HashMap<String, tree_sitter::Node<'a>>,
) {
    out.insert(path.clone(), n);
    for i in 0..n.child_count() {
        let p = if path == "root" {
            i.to_string()
        } else {
            format!("{path}.{i}")
        };
        collect(n.child(i).unwrap(), p, out);
    }
}

#[test]
fn exact_graph_facts_match_original_cst_in_every_mode() {
    for (language, grammar, source) in [
        (
            Language::TypeScript,
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            "// café 😀\r\nfunction λ(a: string, b: number) { const o = {\"😀\": \"line\\n\", [a+b]: 2}; return o; }\r\n",
        ),
        (
            Language::Go,
            tree_sitter_go::LANGUAGE.into(),
            "// café 😀\r\npackage p\r\nimport \"fmt\"\r\nfunc F(a, b int) { fmt.Println(`😀`); }\r\n",
        ),
    ] {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&grammar).unwrap();
        let tree = parser.parse(source, None).unwrap();
        assert!(!tree.root_node().has_error());
        let mut nodes = HashMap::new();
        collect(tree.root_node(), "root".into(), &mut nodes);
        let mut previous_nontext = None;
        for mode in [TextMode::All, TextMode::Leaves, TextMode::None] {
            let mut bytes = Vec::new();
            emit(
                source.as_bytes(),
                "urn:test:unicode/😀?x=%22",
                language,
                mode,
                &mut bytes,
            )
            .unwrap();
            let graph: HashSet<_> = TurtleParser::new()
                .for_slice(&bytes)
                .map(Result::unwrap)
                .collect();
            let subjects: HashSet<_> = graph.iter().map(|t| t.subject.to_string()).collect();
            assert_eq!(
                subjects.len(),
                nodes.values().filter(|n| n.is_named()).count()
            );
            let root = graph
                .iter()
                .find(|t| {
                    t.predicate.as_str() == format!("{AST}type")
                        && t.object == Literal::new_simple_literal(tree.root_node().kind()).into()
                })
                .unwrap();
            let base = root.subject.to_string();
            let base = base
                .trim_start_matches('<')
                .trim_end_matches('>')
                .trim_end_matches("root");
            for (path, n) in &nodes {
                let id = format!("{base}{path}");
                if !n.is_named() {
                    assert!(!subjects.contains(&format!("<{id}>")));
                    continue;
                }
                assert_eq!(
                    objects(&graph, &id, &format!("{AST}type")),
                    vec![&Term::Literal(Literal::new_simple_literal(n.kind()))]
                );
                assert_eq!(
                    objects(&graph, &id, &format!("{DCTERMS}source")),
                    vec![&Term::NamedNode(nn("urn:test:unicode/😀?x=%22"))]
                );
                for (key, number) in [
                    ("startByte", n.start_byte()),
                    ("endByte", n.end_byte()),
                    ("startRow", n.start_position().row),
                    ("startColumn", n.start_position().column),
                    ("endRow", n.end_position().row),
                    ("endColumn", n.end_position().column),
                ] {
                    let observed = objects(&graph, &id, &format!("{AST}{key}"));
                    assert_eq!(observed.len(), 1);
                    let Term::Literal(lit) = observed[0] else {
                        panic!("span not literal")
                    };
                    assert_eq!(lit.value().parse::<usize>().unwrap(), number);
                    let offset = if key.starts_with("start") {
                        n.start_byte()
                    } else {
                        n.end_byte()
                    };
                    let prefix = &source.as_bytes()[..offset];
                    if key.ends_with("Row") {
                        assert_eq!(number, prefix.iter().filter(|&&b| b == b'\n').count());
                    }
                    if key.ends_with("Column") {
                        assert_eq!(
                            number,
                            prefix
                                .iter()
                                .rposition(|&b| b == b'\n')
                                .map_or(offset, |i| offset - i - 1)
                        );
                    }
                }
                let text = objects(&graph, &id, &format!("{AST}text"));
                let should_text = matches!(mode, TextMode::All)
                    || (matches!(mode, TextMode::Leaves) && n.child_count() == 0);
                assert_eq!(text.len(), usize::from(should_text));
                if should_text {
                    assert_eq!(
                        text[0],
                        &Term::Literal(Literal::new_simple_literal(&source[n.byte_range()]))
                    );
                }
                let siblings: Vec<_> = (0..n.child_count())
                    .filter(|&i| n.child(i).unwrap().is_named())
                    .collect();
                for (j, i) in siblings.iter().enumerate() {
                    let child_path = if path == "root" {
                        i.to_string()
                    } else {
                        format!("{path}.{i}")
                    };
                    let child_id = format!("{base}{child_path}");
                    assert_eq!(
                        objects(&graph, &child_id, &format!("{AST}parent")),
                        vec![&Term::NamedNode(nn(&id))]
                    );
                    let next = objects(&graph, &child_id, &format!("{AST}nextSibling"));
                    assert_eq!(next.len(), usize::from(j + 1 < siblings.len()));
                    if j + 1 < siblings.len() {
                        let p = if path == "root" {
                            siblings[j + 1].to_string()
                        } else {
                            format!("{path}.{}", siblings[j + 1])
                        };
                        assert_eq!(next[0], &Term::NamedNode(nn(&format!("{base}{p}"))));
                    }
                }
            }
            let nontext: HashSet<_> = graph
                .iter()
                .filter(|t| t.predicate.as_str() != format!("{AST}text"))
                .cloned()
                .collect();
            if let Some(previous) = previous_nontext {
                assert_eq!(previous, nontext);
            }
            previous_nontext = Some(nontext);
            assert!(
                graph
                    .iter()
                    .any(|t| t.predicate.as_str() == format!("{RDF}type"))
            );
        }
    }
}

#[test]
fn empty_documents_and_strict_missing_tokens() {
    for language in [Language::TypeScript, Language::Go] {
        let mut bytes = Vec::new();
        emit(
            b"",
            "urn:test:empty",
            language,
            TextMode::Leaves,
            &mut bytes,
        )
        .unwrap();
        let graph: Vec<_> = TurtleParser::new()
            .for_slice(&bytes)
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            graph
                .iter()
                .filter(|t| t.predicate.as_str() == format!("{AST}type"))
                .count(),
            1
        );
    }
    for (language, source) in [
        (Language::TypeScript, b"function f() {".as_slice()),
        (Language::Go, b"package p\nfunc F() {".as_slice()),
    ] {
        let mut bytes = Vec::new();
        assert!(
            emit(
                source,
                "urn:test:missing",
                language,
                TextMode::None,
                &mut bytes
            )
            .is_err()
        );
        assert!(bytes.is_empty());
    }
}
