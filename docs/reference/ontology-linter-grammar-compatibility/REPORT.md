# Repolex / Rust grammar compatibility comparison

Status: executed dependency-compatibility probe. Not an RDF-emitter implementation or end-to-end acceptance.

## Result

The published TypeScript and Go ontologies exactly cover the visible named node kinds and all runtime field names in the selected grammars. Their nodeTypeId and fieldId annotations agree with runtime IDs when named/anonymous node distinctions and field_* property names are handled correctly. Ontology ABI, nodeKindCount, and fieldCount metadata also match.

This is **named-node and field-inventory compatibility**, not complete typed coverage of every CST token or proof of an emitter's correctness.

## Exact dependency selection exercised

- tree-sitter = 0.25.10
- tree-sitter-typescript = 0.23.2, LANGUAGE_TYPESCRIPT (not TSX)
- tree-sitter-go = 0.25.0, LANGUAGE
- Cargo dependency closure: probe/Cargo.lock
- Rust probe: probe/src/main.rs
- RDF parsing for this analysis: rdflib 7.6.0; Python is analysis tooling only, not the proposed Rust product runtime.

These are a demonstrated compatible candidate pin set for the CLI. The ontology namespace's v0.25 does not mean every grammar crate must have version 0.25: TypeScript crate 0.23.2 matches this published inventory.

## Acquired ontology sources

- https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/typescript.ttl
- https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/go.ttl

Original downloaded bytes are in inputs/. acquisition.json records URL, byte size, and SHA-256. These pin served bytes, not a verified upstream repository revision or release provenance. No remote ontology files were modified.

## Measured inventory

| Observation | TypeScript | Go |
|---|---:|---:|
| ABI version, matching ontology | 14 | 15 |
| Runtime node-kind IDs, matching metadata | 383 | 219 |
| Distinct visible named node kinds | 177 | 107 |
| Declared language owl:Class terms | 177 | 107 |
| Visible named kinds missing a class | 0 | 0 |
| Named class node-ID mismatches | 0 | 0 |
| Runtime field names | 40 | 35 |
| Fields missing an annotated property | 0 | 0 |
| Annotated field-ID mismatches | 0 | 0 |
| Distinct anonymous visible spellings without dedicated class | 134 | 76 |
| Nodes traversed in actual parsed example | 49 | 46 |
| Parsed-example named kind / field coverage gaps | 0 / 0 | 0 / 0 |

All runtime grammar IDs were enumerated, not sampled. Two short authored source examples were also parsed using the actual Rust grammars: a business record and function per language, with a Unicode comment. Both parsed without errors. They test runtime loading and observed-kind coverage, not comprehensive syntax coverage or Unicode range correctness. Exact source and traversal observations are in probe/inventory.json.

## Full-CST qualifications and emission consequences

### 1. Anonymous tokens do not generally have dedicated classes

The vocabulary class inventory matches visible named nodes, not every punctuation/keyword token. A generic full-tree emitter must not synthesize undeclared language-class IRIs from arbitrary token spelling.

Recommended representation: preserve anonymous node resources as ast:Node with ast:type equal to the actual node-kind string, ast:isNamed false, source positions, and native parent/sibling links. Add a language-specific rdf:type only when supported by the appropriate named-node declaration. A token may share its spelling with a named class (TypeScript string, import, class, etc.); spelling equality does not make that anonymous token an instance of the named class.

This retains the CST without proposing new vocabulary. Implementation must verify core predicates against its pinned core ontology and independently test emitted examples.

### 2. Abstract grammar categories are not concrete missing CST kinds

Static node-types.json has abstract entries absent from the language class inventory:

- TypeScript: declaration, expression, pattern, primary_expression, primary_type, statement, type.
- Go: _expression, _simple_statement, _simple_type, _statement, _type.

These do not represent missing visible named runtime classes. Preserve the distinction between static abstract/supertype entries and actual returned CST nodes; do not generate classes or declare parser incompatibility merely from this static difference.

### 3. Field properties have structural and literal variants

Examples:

- typescript:field_name is an ObjectProperty; typescript:name is a DatatypeProperty. Both have fieldId 25.
- go:field_name is an ObjectProperty; go:name is a DatatypeProperty. Both have fieldId 20.
- typescript:field_return_type is an ObjectProperty; Go's corresponding syntax field is go:field_result, not a language-neutral identical property.

All runtime field IDs have at least one declared representation, but not every field has an ObjectProperty:

- TypeScript literal-only fields: flags, label, optional_chain, property.
- Go literal-only fields: field, label, package.

Never emit a resource object through a DatatypeProperty or blindly create `field_` predicates. Generate an allowlist from actual property declarations. Preserve every child independently through native tree structure even where a field's dedicated property is literal-only. Determine structural-vs-terminal projection against actual CST children and documented ontology semantics before freezing the emitter; named/anonymous status alone is not a terminal/nonterminal test. This comparison establishes available vocabulary and IDs, not upstream producer's literal projection behavior.

### 4. Published isSupertype annotations are not runtime truth

All 177 TypeScript class subjects and all 107 Go class subjects carry true isSupertype annotations. Actual runtime supertype sets are:

- TypeScript: declaration, statement, expression, primary_expression, pattern, type, primary_type.
- Go: _simple_type, _statement, _simple_statement, _expression.

Do not use these published annotations to classify actual runtime supertypes. Preserve original ontology bytes and record the discrepancy; do not patch the remote vocabulary, remap names, or treat every named node as an abstract grammar supertype. The published TypeScript languageName also has the literal value `None`; explicit CLI language selection must not depend on that metadata.

## Reproduction

Build the retained probe in an isolated target directory, then compare its inventory:

```sh
cd docs/reference/ontology-linter-grammar-compatibility
cargo run --locked --quiet --manifest-path probe/Cargo.toml > probe/inventory.json
# Use a Python environment containing rdflib==7.6.0:
python compare.py --probe-dir probe
python verify.py
```

The comparator reuses captured ontology bytes if present. Delete neither original inputs nor receipts when reproducing historical results; use a new directory for a fresh upstream acquisition. The verifier checks the expected bounded findings and inventory consistency, not product behavior.

Initial exploratory comparator errors were corrected: field_* aliases must map to raw grammar field names; class numeric IDs must compare against named kinds rather than anonymous same-spelling tokens; ontology subjects must be queried as RDF URIRefs. The final comparator was rerun after these corrections. They were analysis-code defects, not observed grammar drift.

## Next work

Use the exercised dependency pins and captured vocabularies in the implementation proposal. Resolve text-literal coverage, source-document binding, identity scheme, and precise field projection before emitter acceptance. Implement the Rust emitter with full source-range and independent RDF round-trip tests. SHACL, LSP, and Kakehashi remain downstream milestones, not prerequisites for this CLI.
