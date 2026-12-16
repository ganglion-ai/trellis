use oxrdf::{Literal, NamedNode, NamedOrBlankNode, Term, Triple};
use oxttl::TurtleParser;
use std::collections::{HashMap, HashSet};
use trellis::{AST, DCTERMS, Language, RDF, TextMode, emit};

const OWL: &str = "http://www.w3.org/2002/07/owl#";

#[test]
fn omitted_anonymous_missing_token_is_rejected_before_output() {
    for (language, source) in [
        (Language::TypeScript, "function f() {"),
        (Language::Go, "package p\nfunc F() { println(1 }\n"),
    ] {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&grammar(language)).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let mut stack = vec![tree.root_node()];
        let mut missing_anonymous = false;
        while let Some(node) = stack.pop() {
            missing_anonymous |= node.is_missing() && !node.is_named();
            for i in 0..node.child_count() {
                stack.push(node.child(i).unwrap());
            }
        }
        assert!(
            missing_anonymous,
            "fixture must actually witness an omitted anonymous missing token: {language:?}"
        );
        for mode in [TextMode::All, TextMode::Leaves, TextMode::None] {
            let mut output = Vec::new();
            assert!(
                emit(
                    source.as_bytes(),
                    "urn:test:anonymous-missing",
                    language,
                    mode,
                    &mut output
                )
                .is_err()
            );
            assert!(output.is_empty());
        }
    }
}

#[derive(Clone, Debug)]
struct Witness {
    path: String,
    kind: String,
    named: bool,
    children: usize,
    start_byte: usize,
    end_byte: usize,
    start_row: usize,
    start_column: usize,
    end_row: usize,
    end_column: usize,
    fields: Vec<(usize, String, String, bool, usize)>,
}

fn node_id(root: &str, path: &str) -> String {
    format!("{}{}", root.trim_end_matches("root"), path)
}

fn term_node(value: &str) -> Term {
    Term::NamedNode(NamedNode::new(value).unwrap())
}

fn objects<'a>(graph: &'a HashSet<Triple>, subject: &str, predicate: &str) -> Vec<&'a Term> {
    let subject: NamedOrBlankNode = NamedNode::new(subject).unwrap().into();
    graph
        .iter()
        .filter(|triple| triple.subject == subject && triple.predicate.as_str() == predicate)
        .map(|triple| &triple.object)
        .collect()
}

fn grammar(language: Language) -> tree_sitter::Language {
    match language {
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Language::Go => tree_sitter_go::LANGUAGE.into(),
    }
}

fn namespace(language: Language) -> &'static str {
    match language {
        Language::TypeScript => {
            "https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/typescript/"
        }
        Language::Go => {
            "https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/go/"
        }
    }
}

fn collect(node: tree_sitter::Node<'_>, path: String, out: &mut Vec<Witness>) {
    let fields = (0..node.child_count())
        .filter_map(|index| {
            node.field_name_for_child(index as u32).map(|field| {
                let child = node.child(index).unwrap();
                (
                    index,
                    field.to_owned(),
                    if path == "root" {
                        index.to_string()
                    } else {
                        format!("{path}.{index}")
                    },
                    child.is_named(),
                    child.child_count(),
                )
            })
        })
        .collect();
    out.push(Witness {
        path: path.clone(),
        kind: node.kind().to_owned(),
        named: node.is_named(),
        children: node.child_count(),
        start_byte: node.start_byte(),
        end_byte: node.end_byte(),
        start_row: node.start_position().row,
        start_column: node.start_position().column,
        end_row: node.end_position().row,
        end_column: node.end_position().column,
        fields,
    });
    for index in 0..node.child_count() {
        let child_path = if path == "root" {
            index.to_string()
        } else {
            format!("{path}.{index}")
        };
        collect(node.child(index).unwrap(), child_path, out);
    }
}

fn cst(language: Language, source: &str) -> Vec<Witness> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&grammar(language)).unwrap();
    let tree = parser.parse(source, None).unwrap();
    assert!(
        !tree.root_node().has_error(),
        "fixture must parse: {source}"
    );
    let mut witnesses = Vec::new();
    collect(tree.root_node(), "root".to_owned(), &mut witnesses);
    witnesses
}

fn vocabulary_properties(language: Language) -> HashSet<(String, String)> {
    let input = match language {
        Language::TypeScript => include_bytes!(
            "../docs/reference/ontology-linter-grammar-compatibility/inputs/typescript.ttl"
        )
        .as_slice(),
        Language::Go => {
            include_bytes!("../docs/reference/ontology-linter-grammar-compatibility/inputs/go.ttl")
                .as_slice()
        }
    };
    TurtleParser::new()
        .for_slice(input)
        .map(Result::unwrap)
        .filter_map(
            |triple| match (&triple.subject, triple.predicate.as_str(), &triple.object) {
                (NamedOrBlankNode::NamedNode(subject), predicate, Term::NamedNode(kind))
                    if predicate == format!("{RDF}type")
                        && (kind.as_str() == format!("{OWL}ObjectProperty")
                            || kind.as_str() == format!("{OWL}DatatypeProperty")) =>
                {
                    Some((subject.as_str().to_owned(), kind.as_str().to_owned()))
                }
                _ => None,
            },
        )
        .collect()
}

fn graph(language: Language, source: &str, mode: TextMode) -> HashSet<Triple> {
    let mut output = Vec::new();
    emit(
        source.as_bytes(),
        "urn:acceptance:structural/😀",
        language,
        mode,
        &mut output,
    )
    .unwrap();
    TurtleParser::new()
        .for_slice(&output)
        .map(Result::unwrap)
        .collect()
}

fn root_iri(graph: &HashSet<Triple>) -> String {
    graph
        .iter()
        .find_map(|triple| {
            (triple.predicate.as_str() == format!("{AST}type")
                && triple.subject.to_string().contains(":node:root"))
            .then(|| {
                triple
                    .subject
                    .to_string()
                    .trim_matches(['<', '>'])
                    .to_owned()
            })
        })
        .expect("root IRI")
}

#[test]
fn broader_real_constructs_match_actual_cst_paths_fields_and_comments() {
    let samples = [
        (
            Language::TypeScript,
            "// named TS comment 😀\r\nimport { readFile as read } from \"node:fs\";\r\ninterface Box<T extends string> { value: T; map<U>(f: (v: T) => U): Box<U>; }\r\nclass Store<T> implements Box<T> {\r\n  value: T;\r\n  constructor(value: T) { this.value = value; }\r\n  map<U>(f: (v: T) => U): Box<U> { for (let i = 0; i < 2; i++) { if (i === 1) return new Store(f(this.value)); } return this as unknown as Box<U>; }\r\n}\r\nconst records = [{\"same\": \"literal\"}, {\"same\": \"literal\"}, {[read.name]: \"computed\"}];\r\n",
        ),
        (
            Language::Go,
            "// named Go comment 😀\r\npackage sample\r\nimport (\r\n  \"fmt\"\r\n  alias \"strings\"\r\n)\r\nvar first, second string\r\ntype Box[T ~string] interface { Map(func(T) T) T }\r\ntype Store[T ~string] struct { Value T; Tags []string }\r\nfunc (s Store[T]) Map(f func(T) T) T {\r\n  for i := 0; i < 2; i++ { if i == 1 { return f(s.Value) } }\r\n  switch s.Value { default: return f(s.Value) }\r\n}\r\nfunc main() { fmt.Println(Store[string]{Value: \"same\", Tags: []string{\"same\", \"same\"}}) }\r\n",
        ),
    ];

    for (language, source) in samples {
        let witnesses = cst(language, source);
        let named: HashMap<_, _> = witnesses
            .iter()
            .filter(|witness| witness.named)
            .map(|witness| (witness.path.as_str(), witness))
            .collect();
        let by_path: HashMap<_, _> = witnesses
            .iter()
            .map(|witness| (witness.path.as_str(), witness))
            .collect();
        assert!(
            witnesses
                .iter()
                .any(|witness| witness.kind == "comment" && witness.named)
        );
        assert!(
            witnesses
                .iter()
                .filter(|witness| !witness.fields.is_empty())
                .count()
                > 12
        );
        assert!(
            witnesses
                .iter()
                .flat_map(|witness| &witness.fields)
                .filter(|(_, field, _, _, _)| field == "name")
                .count()
                >= 3
        );
        assert!(
            witnesses
                .iter()
                .flat_map(|witness| &witness.fields)
                .filter(|(_, field, _, _, _)| matches!(field.as_str(), "key" | "path"))
                .count()
                >= 2,
            "the fixture must witness repeated field occurrences"
        );
        if matches!(language, Language::TypeScript) {
            assert!(witnesses.iter().any(|witness| {
                witness.fields.iter().any(|(_, field, child_path, _, _)| {
                    field == "key" && by_path[child_path.as_str()].kind == "string"
                })
            }));
            assert!(witnesses.iter().any(|witness| {
                witness.fields.iter().any(|(_, field, child_path, _, _)| {
                    field == "key" && by_path[child_path.as_str()].kind == "computed_property_name"
                })
            }));
        }

        let declarations = vocabulary_properties(language);
        if matches!(language, Language::Go) {
            assert!(
                witnesses.iter().any(|w| w
                    .fields
                    .iter()
                    .filter(|(_, field, _, _, _)| field == "name")
                    .count()
                    >= 2),
                "require repeated field values on the SAME owner"
            );
        }
        let ns = namespace(language);
        let mut nontext = None;
        for mode in [TextMode::All, TextMode::Leaves, TextMode::None] {
            let emitted = graph(language, source, mode);
            let root = root_iri(&emitted);
            let subjects: HashSet<_> = emitted
                .iter()
                .map(|triple| triple.subject.clone())
                .collect();
            assert_eq!(subjects.len(), named.len(), "{language:?} {mode:?}");
            assert!(
                emitted
                    .iter()
                    .all(|triple| !matches!(triple.subject, NamedOrBlankNode::BlankNode(_)))
            );
            assert!(
                emitted
                    .iter()
                    .all(|triple| !matches!(triple.object, Term::BlankNode(_)))
            );
            assert!(emitted.iter().all(|triple| match &triple.object {
                Term::NamedNode(node) if node.as_str().starts_with("urn:source-rdf:") => {
                    subjects.contains(&NamedOrBlankNode::NamedNode(node.clone()))
                }
                _ => true,
            }));

            for witness in named.values() {
                let id = node_id(&root, witness.path.as_str());
                assert_eq!(
                    objects(&emitted, &id, &format!("{DCTERMS}source")),
                    vec![&term_node("urn:acceptance:structural/😀")],
                    "{} {}",
                    language.name(),
                    witness.path
                );
                assert_eq!(
                    objects(&emitted, &id, &format!("{AST}type")),
                    vec![&Term::Literal(Literal::new_simple_literal(&witness.kind))]
                );
                let expected_text = matches!(mode, TextMode::All)
                    || (matches!(mode, TextMode::Leaves) && witness.children == 0);
                let text = objects(&emitted, &id, &format!("{AST}text"));
                assert_eq!(text.len(), usize::from(expected_text));
                if expected_text {
                    assert_eq!(
                        text[0],
                        &Term::Literal(Literal::new_simple_literal(
                            &source[witness.start_byte..witness.end_byte]
                        ))
                    );
                }

                let mut expected_fields: HashMap<String, HashSet<Term>> = HashMap::new();
                for (_, field, child_path, child_is_named, child_count) in &witness.fields {
                    let object_predicate = format!("{ns}field_{field}");
                    let literal_predicate = format!("{ns}{field}");
                    let child = by_path[child_path.as_str()];
                    let expect_object = *child_is_named
                        && declarations
                            .contains(&(object_predicate.clone(), format!("{OWL}ObjectProperty")));
                    if expect_object {
                        expected_fields
                            .entry(object_predicate)
                            .or_default()
                            .insert(term_node(&node_id(&root, child_path)));
                    } else {
                        expected_fields.entry(object_predicate).or_default();
                    }
                    let literal_eligible = *child_count == 0
                        || matches!(
                            child.kind.as_str(),
                            "string" | "interpreted_string_literal" | "raw_string_literal"
                        );
                    let expect_literal = literal_eligible
                        && declarations.contains(&(
                            literal_predicate.clone(),
                            format!("{OWL}DatatypeProperty"),
                        ));
                    if expect_literal {
                        expected_fields
                            .entry(literal_predicate)
                            .or_default()
                            .insert(Term::Literal(Literal::new_simple_literal(
                                &source[child.start_byte..child.end_byte],
                            )));
                    } else {
                        expected_fields.entry(literal_predicate).or_default();
                    }
                }
                for (predicate, expected) in expected_fields {
                    let actual: HashSet<_> = objects(&emitted, &id, &predicate)
                        .into_iter()
                        .cloned()
                        .collect();
                    assert_eq!(
                        actual,
                        expected,
                        "{} field at {}: {predicate}",
                        language.name(),
                        witness.path
                    );
                }
            }
            let current: HashSet<_> = emitted
                .into_iter()
                .filter(|triple| triple.predicate.as_str() != format!("{AST}text"))
                .collect();
            if let Some(previous) = nontext {
                assert_eq!(previous, current, "non-text graph changed in {mode:?}");
            }
            nontext = Some(current);
        }
    }
}

#[test]
fn byte_coordinates_reconcile_mixed_newlines_and_non_bmp_source() {
    for (language, source) in [
        (
            Language::TypeScript,
            "// 😀\r\nconst café = \"\r\";\nconst rocket = \"🚀\";\rlet x = café;",
        ),
        (
            Language::Go,
            "// 😀\r\npackage café\nvar carriage = \"\r\"\r\nvar rocket = \"🚀\"",
        ),
    ] {
        let witnesses = cst(language, source);
        let emitted = graph(language, source, TextMode::None);
        let root = root_iri(&emitted);
        for witness in witnesses.iter().filter(|witness| witness.named) {
            let id = node_id(&root, &witness.path);
            for (predicate, actual, byte) in [
                ("startByte", witness.start_byte, witness.start_byte),
                ("endByte", witness.end_byte, witness.end_byte),
                ("startRow", witness.start_row, witness.start_byte),
                ("endRow", witness.end_row, witness.end_byte),
                ("startColumn", witness.start_column, witness.start_byte),
                ("endColumn", witness.end_column, witness.end_byte),
            ] {
                let observed = objects(&emitted, &id, &format!("{AST}{predicate}"));
                assert_eq!(observed.len(), 1);
                let Term::Literal(value) = observed[0] else {
                    panic!("coordinate is not a literal")
                };
                assert_eq!(value.value().parse::<usize>().unwrap(), actual);
                let prefix = &source.as_bytes()[..byte];
                if predicate.ends_with("Row") {
                    assert_eq!(actual, prefix.iter().filter(|&&b| b == b'\n').count());
                }
                if predicate.ends_with("Column") {
                    assert_eq!(
                        actual,
                        prefix
                            .iter()
                            .rposition(|&b| b == b'\n')
                            .map_or(byte, |newline| byte - newline - 1)
                    );
                }
            }
        }
    }
}

#[test]
fn equal_spans_keep_distinct_paths_and_empty_roots_are_valid_zero_width_nodes() {
    for (language, source) in [
        (Language::TypeScript, "const x = ((value));"),
        (Language::Go, "package p\nvar x = ((value))\n"),
    ] {
        let witnesses = cst(language, source);
        let same_span: Vec<_> = witnesses
            .iter()
            .filter(|witness| witness.named)
            .fold(
                HashMap::<(usize, usize), Vec<&Witness>>::new(),
                |mut groups, witness| {
                    groups
                        .entry((witness.start_byte, witness.end_byte))
                        .or_default()
                        .push(witness);
                    groups
                },
            )
            .into_values()
            .find(|group| group.len() > 1)
            .expect("the real grammar fixture must have repeated named-node spans");
        let emitted = graph(language, source, TextMode::None);
        let root = root_iri(&emitted);
        let ids: HashSet<_> = same_span
            .iter()
            .map(|witness| node_id(&root, &witness.path))
            .collect();
        assert_eq!(ids.len(), same_span.len());
        for id in ids {
            assert!(!objects(&emitted, &id, &format!("{AST}type")).is_empty());
        }
    }

    for language in [Language::TypeScript, Language::Go] {
        let witnesses = cst(language, "");
        assert_eq!(witnesses.len(), 1);
        assert!(witnesses[0].named);
        assert_eq!((witnesses[0].start_byte, witnesses[0].end_byte), (0, 0));
        let emitted = graph(language, "", TextMode::Leaves);
        let root = root_iri(&emitted);
        assert_eq!(
            objects(&emitted, &root, &format!("{AST}text")),
            vec![&Term::Literal(Literal::new_simple_literal(""))]
        );
        let mut output = Vec::new();
        assert!(
            emit(
                b"function broken( {",
                "urn:acceptance:missing",
                language,
                TextMode::None,
                &mut output,
            )
            .is_err()
        );
        assert!(output.is_empty());
    }
}
