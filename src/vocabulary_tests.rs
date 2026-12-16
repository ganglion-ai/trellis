use super::*;

#[test]
fn malformed_extra_annotation_is_rejected() {
    let mut vocab = Vocabulary::load(Language::Go).unwrap();
    vocab.graph.insert(triple(
        &iri(format!("{}identifier", vocab.ns)),
        format!("{}nodeTypeId", vocab.ns),
        Literal::new_simple_literal("not-an-integer"),
    ));
    assert!(vocab.validate_runtime(Language::Go).is_err());
}

#[test]
fn full_runtime_inventory_matches_pinned_vocabulary() {
    for language in [Language::TypeScript, Language::Go] {
        Vocabulary::load(language)
            .unwrap()
            .validate_runtime(language)
            .unwrap();
    }
}

#[test]
fn corrupted_inventory_is_rejected_before_any_output() {
    for language in [Language::TypeScript, Language::Go] {
        for suffix in [
            "identifier",
            "field_name",
            "name",
            "nodeTypeId",
            "fieldId",
            "abiVersion",
        ] {
            let mut vocab = Vocabulary::load(language).unwrap();
            let term = format!("{}{suffix}", vocab.ns);
            vocab
                .graph
                .retain(|t| t.subject != iri(&term).into() && t.predicate.as_str() != term);
            let source = match language {
                Language::TypeScript => b"const x = 1;".as_slice(),
                Language::Go => b"package p\n".as_slice(),
            };
            let mut output = Vec::new();
            let result = emit_with_vocabulary(
                source,
                "urn:test:vocab",
                language,
                TextMode::None,
                &mut output,
                vocab,
            );
            assert!(
                matches!(result, Err(Error::Extraction(_))),
                "accepted removed {term}"
            );
            assert!(output.is_empty());
        }
    }
}

#[test]
fn wrong_ids_and_extra_terms_are_rejected() {
    for language in [Language::TypeScript, Language::Go] {
        for (subject, annotation) in [
            ("identifier", "nodeTypeId"),
            ("field_name", "fieldId"),
            ("", "nodeKindCount"),
            ("", "fieldCount"),
        ] {
            let mut vocab = Vocabulary::load(language).unwrap();
            let s = iri(format!("{}{subject}", vocab.ns));
            let p = format!("{}{annotation}", vocab.ns);
            vocab
                .graph
                .retain(|t| !(t.subject == s.clone().into() && t.predicate.as_str() == p));
            vocab.graph.insert(triple(&s, p, Literal::from(99999)));
            assert!(vocab.validate_runtime(language).is_err());
        }
        let mut vocab = Vocabulary::load(language).unwrap();
        vocab.graph.insert(triple(
            &iri(format!("{}invented", vocab.ns)),
            format!("{RDF}type"),
            iri(format!("{OWL}Class")),
        ));
        assert!(vocab.validate_runtime(language).is_err());
    }
}
