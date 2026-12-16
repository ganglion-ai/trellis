//! Source-linked named-node projection of TypeScript and Go.

mod decode;
#[cfg(test)]
mod vocabulary_tests;

use oxrdf::{Literal, NamedNode, Term, Triple};
use oxttl::{TurtleParser, TurtleSerializer};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io::Write};

pub const AST: &str = "https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/";
pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
pub const DCTERMS: &str = "http://purl.org/dc/terms/";
const OWL: &str = "http://www.w3.org/2002/07/owl#";

#[derive(Clone, Copy, Debug)]
pub enum Language {
    TypeScript,
    Go,
}

impl Language {
    pub fn name(self) -> &'static str {
        match self {
            Self::TypeScript => "typescript",
            Self::Go => "go",
        }
    }
    fn grammar(self) -> tree_sitter::Language {
        match self {
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
        }
    }
    fn descriptor(self) -> &'static str {
        match self {
            Self::TypeScript => "tree-sitter-typescript@0.23.2:typescript",
            Self::Go => "tree-sitter-go@0.25.0:go",
        }
    }
    fn namespace(self) -> String {
        format!(
            "https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/{}/",
            self.name()
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum TextMode {
    #[default]
    All,
    Leaves,
    None,
}

#[derive(Debug)]
pub enum Error {
    Input(String),
    Extraction(String),
    Output(std::io::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Input(s) | Self::Extraction(s) => f.write_str(s),
            Self::Output(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for Error {}

/// Unavailable lexical observations. Consumers requiring them must reject coverage.
#[derive(Debug, Default)]
pub struct Report {
    pub warnings: Vec<String>,
}

fn iri(s: impl Into<String>) -> NamedNode {
    // All dynamic external IRIs are validated before reaching this helper.
    NamedNode::new(s).expect("validated or fixed IRI")
}
fn triple(s: &NamedNode, p: impl Into<String>, o: impl Into<Term>) -> Triple {
    Triple::new(s.clone(), iri(p), o.into())
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

struct Vocabulary {
    graph: HashSet<Triple>,
    ns: String,
}
impl Vocabulary {
    fn load(language: Language) -> Result<Self, Error> {
        let lang = match language {
            Language::TypeScript => include_bytes!(
                "../docs/reference/ontology-linter-grammar-compatibility/inputs/typescript.ttl"
            )
            .as_slice(),
            Language::Go => include_bytes!(
                "../docs/reference/ontology-linter-grammar-compatibility/inputs/go.ttl"
            )
            .as_slice(),
        };
        let mut graph = HashSet::new();
        for bytes in [lang, include_bytes!("../vocab/core.ttl").as_slice()] {
            for t in TurtleParser::new().for_slice(bytes) {
                graph.insert(t.map_err(|e| Error::Extraction(format!("vocabulary: {e}")))?);
            }
        }
        let vocab = Self {
            graph,
            ns: language.namespace(),
        };
        for (term, kind) in [
            ("Node", "Class"),
            ("parent", "ObjectProperty"),
            ("nextSibling", "ObjectProperty"),
            ("type", "DatatypeProperty"),
            ("isNamed", "DatatypeProperty"),
            ("text", "DatatypeProperty"),
            ("startByte", "DatatypeProperty"),
            ("endByte", "DatatypeProperty"),
            ("startRow", "DatatypeProperty"),
            ("endRow", "DatatypeProperty"),
            ("startColumn", "DatatypeProperty"),
            ("endColumn", "DatatypeProperty"),
        ] {
            if !vocab.declared(&format!("{AST}{term}"), kind) {
                return Err(Error::Extraction(format!("undeclared core term {term}")));
            }
        }
        Ok(vocab)
    }
    fn declared(&self, term: &str, kind: &str) -> bool {
        self.graph.contains(&triple(
            &iri(term),
            format!("{RDF}type"),
            iri(format!("{OWL}{kind}")),
        ))
    }

    fn numeric_values(&self, subject: &str, property: &str) -> Option<HashSet<u64>> {
        let subject = iri(subject).into();
        self.graph
            .iter()
            .filter(|t| t.subject == subject && t.predicate.as_str() == property)
            .map(|t| {
                if let Term::Literal(value) = &t.object {
                    value.value().parse().ok()
                } else {
                    None
                }
            })
            .collect()
    }

    fn terms_of_type(&self, kind: &str) -> HashSet<String> {
        let type_predicate = format!("{RDF}type");
        let expected_type = iri(format!("{OWL}{kind}")).into();
        self.graph
            .iter()
            .filter_map(|t| {
                if t.predicate.as_str() == type_predicate && t.object == expected_type {
                    if let oxrdf::NamedOrBlankNode::NamedNode(subject) = &t.subject {
                        return subject.as_str().strip_prefix(&self.ns).map(str::to_owned);
                    }
                }
                None
            })
            .collect()
    }

    fn validate_runtime(&self, language: Language) -> Result<(), Error> {
        let grammar = language.grammar();
        let invalid = |detail: &str| {
            Error::Extraction(format!(
                "{} vocabulary/runtime mismatch: {detail}",
                language.name()
            ))
        };
        for (key, expected) in [
            ("abiVersion", grammar.abi_version()),
            ("nodeKindCount", grammar.node_kind_count()),
            ("fieldCount", grammar.field_count()),
        ] {
            if self.numeric_values(&self.ns, &format!("{}{key}", self.ns))
                != Some(HashSet::from([expected as u64]))
            {
                return Err(invalid(key));
            }
        }
        let mut kinds = std::collections::HashMap::<String, HashSet<u64>>::new();
        for id in 0..grammar.node_kind_count() {
            if grammar.node_kind_is_named(id as u16) && grammar.node_kind_is_visible(id as u16) {
                let name = grammar
                    .node_kind_for_id(id as u16)
                    .ok_or_else(|| invalid("missing runtime kind"))?;
                kinds.entry(name.to_owned()).or_default().insert(id as u64);
            }
        }
        if self.terms_of_type("Class") != kinds.keys().cloned().collect() {
            return Err(invalid("named class inventory"));
        }
        for (name, ids) in kinds {
            if self.numeric_values(
                &format!("{}{name}", self.ns),
                &format!("{}nodeTypeId", self.ns),
            ) != Some(ids)
            {
                return Err(invalid(&format!("nodeTypeId for {name}")));
            }
        }
        // Bind both object/literal variants to the independently captured
        // declaration inventory, including fields with only literal variants.
        let captured: serde_json::Value = serde_json::from_str(include_str!(
            "../docs/reference/ontology-linter-grammar-compatibility/comparison.json"
        ))
        .map_err(|e| invalid(&format!("captured inventory: {e}")))?;
        let captured = &captured[language.name()];
        let mut covered = HashSet::new();
        for (kind, key) in [
            ("ObjectProperty", "object_properties"),
            ("DatatypeProperty", "datatype_properties"),
        ] {
            let expected: HashSet<String> = captured[key]
                .as_array()
                .ok_or_else(|| invalid("captured property inventory"))?
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            if self.terms_of_type(kind) != expected {
                return Err(invalid(&format!("{kind} inventory")));
            }
            for property in expected {
                let field = property.strip_prefix("field_").unwrap_or(&property);
                let id = (1..=grammar.field_count())
                    .find(|&id| grammar.field_name_for_id(id as u16) == Some(field))
                    .ok_or_else(|| invalid(&format!("unknown field {field}")))?;
                if self.numeric_values(
                    &format!("{}{property}", self.ns),
                    &format!("{}fieldId", self.ns),
                ) != Some(HashSet::from([id as u64]))
                {
                    return Err(invalid(&format!("fieldId for {property}")));
                }
                covered.insert(id);
            }
        }
        if covered.len() != grammar.field_count() {
            return Err(invalid("uncovered runtime fields"));
        }
        Ok(())
    }
}

/// Emit a strict named-node projection. Columns are zero-based byte columns.
/// No bytes are written until parsing and extraction validation have succeeded.
pub fn emit(
    source: &[u8],
    document_uri: &str,
    language: Language,
    mode: TextMode,
    writer: impl Write,
) -> Result<Report, Error> {
    emit_with_vocabulary(
        source,
        document_uri,
        language,
        mode,
        writer,
        Vocabulary::load(language)?,
    )
}

fn emit_with_vocabulary(
    source: &[u8],
    document_uri: &str,
    language: Language,
    mode: TextMode,
    writer: impl Write,
    vocab: Vocabulary,
) -> Result<Report, Error> {
    let source =
        std::str::from_utf8(source).map_err(|e| Error::Input(format!("invalid UTF-8: {e}")))?;
    oxiri::Iri::parse(document_uri)
        .map_err(|e| Error::Input(format!("invalid absolute document IRI: {e}")))?;
    let document = NamedNode::new(document_uri).map_err(|e| Error::Input(e.to_string()))?;
    vocab.validate_runtime(language)?;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&language.grammar())
        .map_err(|e| Error::Extraction(e.to_string()))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| Error::Extraction("parser cancelled".into()))?;
    let mut pending = vec![tree.root_node()];
    while let Some(n) = pending.pop() {
        if n.is_error() || n.is_missing() {
            return Err(Error::Extraction(format!(
                "{document_uri}: parse error/missing {} at byte {} (row {}, byte-column {})",
                n.kind(),
                n.start_byte(),
                n.start_position().row,
                n.start_position().column
            )));
        }
        for i in 0..n.child_count() {
            pending.push(n.child(i).expect("child"));
        }
    }
    let encoding = serde_json::to_vec(&[
        "source-rdf-snapshot-v1",
        document_uri,
        &digest(source.as_bytes()),
        "tree-sitter@0.25.10",
        language.descriptor(),
    ])
    .map_err(|e| Error::Extraction(e.to_string()))?;
    let snapshot = digest(&encoding);
    let mut triples = Vec::new();
    let mut report = Report::default();
    let mut walker = Walker {
        source,
        document,
        vocab: &vocab,
        snapshot: &snapshot,
        mode,
        triples: &mut triples,
        report: &mut report,
    };
    walker.visit(tree.root_node(), "root", None)?;
    let mut serializer = TurtleSerializer::new();
    for (prefix, ns) in [
        ("ast", AST),
        ("lang", &vocab.ns),
        ("rdf", RDF),
        ("xsd", XSD),
        ("dcterms", DCTERMS),
    ] {
        serializer = serializer
            .with_prefix(prefix, ns)
            .map_err(|e| Error::Extraction(e.to_string()))?;
    }
    let mut serializer = serializer.for_writer(writer);
    for t in &triples {
        serializer.serialize_triple(t).map_err(Error::Output)?;
    }
    serializer
        .finish()
        .map_err(Error::Output)?
        .flush()
        .map_err(Error::Output)?;
    Ok(report)
}

struct Walker<'a> {
    source: &'a str,
    document: NamedNode,
    vocab: &'a Vocabulary,
    snapshot: &'a str,
    mode: TextMode,
    triples: &'a mut Vec<Triple>,
    report: &'a mut Report,
}
impl Walker<'_> {
    fn node(&self, path: &str) -> NamedNode {
        iri(format!(
            "urn:source-rdf:sha256:{}:node:{path}",
            self.snapshot
        ))
    }
    fn child_path(path: &str, i: usize) -> String {
        if path == "root" {
            i.to_string()
        } else {
            format!("{path}.{i}")
        }
    }
    fn visit(
        &mut self,
        n: tree_sitter::Node<'_>,
        path: &str,
        parent: Option<&NamedNode>,
    ) -> Result<(), Error> {
        let id = self.node(path);
        let class = format!("{}{}", self.vocab.ns, n.kind());
        if !self.vocab.declared(&class, "Class") {
            return Err(Error::Extraction(format!(
                "undeclared named class {}",
                n.kind()
            )));
        }
        self.triples
            .push(triple(&id, format!("{RDF}type"), iri(format!("{AST}Node"))));
        self.triples
            .push(triple(&id, format!("{RDF}type"), iri(class)));
        self.triples.push(triple(
            &id,
            format!("{AST}type"),
            Literal::new_simple_literal(n.kind()),
        ));
        self.triples
            .push(triple(&id, format!("{AST}isNamed"), Literal::from(true)));
        self.triples.push(triple(
            &id,
            format!("{DCTERMS}source"),
            self.document.clone(),
        ));
        for (key, value) in [
            ("startByte", n.start_byte()),
            ("endByte", n.end_byte()),
            ("startRow", n.start_position().row),
            ("endRow", n.end_position().row),
            ("startColumn", n.start_position().column),
            ("endColumn", n.end_position().column),
        ] {
            self.triples.push(triple(
                &id,
                format!("{AST}{key}"),
                Literal::new_typed_literal(
                    value.to_string(),
                    iri(format!("{XSD}nonNegativeInteger")),
                ),
            ));
        }
        if matches!(self.mode, TextMode::All)
            || (matches!(self.mode, TextMode::Leaves) && n.child_count() == 0)
        {
            self.triples.push(triple(
                &id,
                format!("{AST}text"),
                Literal::new_simple_literal(&self.source[n.byte_range()]),
            ));
        }
        if let Some(parent) = parent {
            self.triples
                .push(triple(&id, format!("{AST}parent"), parent.clone()));
        }
        match decode::decode(n.kind(), &self.source[n.byte_range()]) {
            Some(Ok(value)) => self.triples.push(triple(
                &id,
                format!("{RDF}value"),
                Literal::new_simple_literal(value),
            )),
            Some(Err(reason)) => self.report.warnings.push(format!(
                "{}: unsupported decoded value at byte {}: {reason}",
                self.document,
                n.start_byte(),
            )),
            None if matches!(n.kind(), "template_string" | "template_literal_type") => {
                self.report.warnings.push(format!(
                    "{}: unsupported template decoding at byte {}",
                    self.document,
                    n.start_byte(),
                ));
            }
            None => {}
        }
        let mut previous: Option<NamedNode> = None;
        for i in 0..n.child_count() {
            let child = n.child(i).expect("child");
            let child_path = Self::child_path(path, i);
            let child_id = self.node(&child_path);
            if let Some(field) = n.field_name_for_child(i as u32) {
                let object_property = format!("{}field_{field}", self.vocab.ns);
                if child.is_named() && self.vocab.declared(&object_property, "ObjectProperty") {
                    self.triples
                        .push(triple(&id, object_property, child_id.clone()));
                }
                let literal_property = format!("{}{field}", self.vocab.ns);
                if (child.child_count() == 0
                    || matches!(
                        child.kind(),
                        "string" | "interpreted_string_literal" | "raw_string_literal"
                    ))
                    && self.vocab.declared(&literal_property, "DatatypeProperty")
                {
                    self.triples.push(triple(
                        &id,
                        literal_property,
                        Literal::new_simple_literal(&self.source[child.byte_range()]),
                    ));
                }
            }
            if child.is_named() {
                if let Some(prev) = previous {
                    self.triples
                        .push(triple(&prev, format!("{AST}nextSibling"), child_id.clone()));
                }
                previous = Some(child_id);
                self.visit(child, &child_path, Some(&id))?;
            }
        }
        Ok(())
    }
}
