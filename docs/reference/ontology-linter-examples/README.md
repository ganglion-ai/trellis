# Worked source-to-Turtle examples

Status: executed documentation/reference examples. This is not the production Rust CLI and does not establish upstream emitter equivalence. Source parsing is real Rust Tree-sitter; RDF reference generation/checking is Python using RDFLib 7.6.0.

## Sources and observed trees

`example.ts` contains exactly (including a final LF):

```typescript
function approve(): boolean { return true; }
```

`example.go` contains exactly (including a final LF):

```go
package loans
func Approve() bool { return true }
```

The Rust probe uses tree-sitter 0.25.10, tree-sitter-typescript 0.23.2, and tree-sitter-go 0.25.0, with its own retained Cargo.lock. It records the actual full CST in observed.json: names, named status, original child-index paths, field roles, byte/row/column positions, child counts and exact source slices. It does not infer a tree from a hand-drawn example.

The named projections contain 9 TypeScript nodes and 12 Go nodes. Anonymous punctuation and keywords have no emitted resources. Parent/nextSibling describe the named projection; child-index paths still use the full original CST.

## Reading the structural fields

Within the TypeScript snapshot, the function has path `0`:

```turtle
# `n:` abbreviates that example's snapshot-specific node namespace.
n:0 lang:field_name n:0.1 ;
    lang:name "approve" ;
    lang:field_parameters n:0.2 ;
    lang:field_return_type n:0.3 ;
    lang:field_body n:0.4 .
```

Within the Go snapshot, the function has path `1` (the package clause comes first):

```turtle
n:1 lang:field_name n:1.1 ;
    lang:name "Approve" ;
    lang:field_parameters n:1.2 ;
    lang:field_result n:1.3 ;
    lang:field_body n:1.4 .
```

These abbreviated excerpts are actual generated field relationships. `lang:` has a different verified language namespace in each file. They deliberately do not pretend the two grammars have identical field structure. Complete Turtle files contain the real absolute IRIs, node types, coordinates, text and parent/sibling relationships.

## Proposed concrete identity encoding v1

Source digest: SHA-256 of the exact original UTF-8 input bytes, expressed as lowercase hexadecimal. No newline normalization or BOM removal.

Snapshot identity input is this ordered JSON array of strings:

```text
[
  "source-rdf-snapshot-v1",
  logical_document_uri,
  source_sha256_lowercase_hex,
  "tree-sitter@0.25.10",
  selected_grammar_descriptor
]
```

Descriptors in this example are `tree-sitter-typescript@0.23.2:typescript` and `tree-sitter-go@0.25.0:go`.

Encode as UTF-8 JSON with no insignificant whitespace or BOM, fixed array order, and ordinary JSON string escaping: quote/backslash escaped, control characters escaped using their short JSON escape when available and lowercase `\u00xx` otherwise; other Unicode scalar values remain UTF-8. Do not normalize Unicode or silently rewrite an explicitly supplied document URI. Reject invalid Unicode inputs rather than introducing surrogate-dependent encodings. No numeric or object-key canonicalization is involved because every element is a string.

Take SHA-256 of those bytes. manifest.json retains both the input array and its exact UTF-8 hexadecimal encoding as a cross-language test vector.

Node IRI:

```text
urn:source-rdf:sha256:<snapshot-digest>:node:root
urn:source-rdf:sha256:<snapshot-digest>:node:<dot-separated-original-CST-child-indices>
```

Indices are zero-based unsigned decimal without leading zeros. The root uses the literal token `root`; it does not use an empty suffix. These are proposed project instance identifiers, not new Repolex vocabulary terms.

Computed snapshot digests:

- TypeScript: `47e65c0b5c85944332ae266a0ee91683bb81c966bc24b661cfd158e8e0c7a3f7`
- Go: `e2f091bf13bc4bad9f0806c279031eb6151023e0881a9d2bc232eee2d4715530`

Text mode and Turtle formatting are excluded from node identity. The extraction/output profile remains separate. A modified/forked parser must use a distinct descriptor rather than claim an unchanged stock identity; implementation must bind the selected distribution to dependency source/checksum receipts, not package-name strings alone.

This encoding concretizes the approved SHA-256/document-scoped model for review. It is not a claim that the same identity survives source edits or that a hash authenticates an emitter.

## Exact graph projection exercised

Each retained node receives:

- rdf:type ast:Node and its declared grammar-specific class.
- ast:type and ast:isNamed true.
- ast:startByte/endByte/startRow/startColumn/endRow/endColumn as xsd:nonNegativeInteger.
- ast:parent except for the root.
- ast:nextSibling except for the final retained child of a parent.
- ast:text according to all/leaves/none.
- Exactly one dcterms:source IRI pointing to the logical source document on every emitted node, in every text mode (owner-selected source-link option B).
- Declared structural fields pointing to retained immediate named children.
- Declared datatype field conveniences for original-CST leaves (child_count == 0), using their exact source lexemes.

The last rule is the historical terminal-leaf proposal exercised here, not the complete production lexical contract. It produces name literals correctly in these examples. The owner subsequently clarified that `all` is a development aid and operational `leaves`/`none` must retain supported useful lexical facts even when constructs have internal children. Complex/repeated/string-valued fields therefore need a bounded extraction table and dedicated acceptance fixtures; no general field compatibility is established here. No language-specific semantic values or full subtree strings are invented for literal-only properties.

## Files and checks

- `typescript.all.ttl`, `typescript.leaves.ttl`, `typescript.none.ttl`
- `go.all.ttl`, `go.leaves.ttl`, `go.none.ttl`
- `manifest.json`: identity vectors, source/serialized-byte hashes, node paths, and measured graph sizes.
- `observed.json`: actual Rust parse output.
- `probe/`: reproducible Rust observer and Cargo.lock.
- `generate.py`: reference projection and verification.

Measured graph sizes:

| Language | all triples/text values | leaves triples/text values | none triples/text values |
|---|---:|---:|---:|
| TypeScript | 124 / 9 | 117 / 2 | 115 / 0 |
| Go | 164 / 12 | 156 / 4 | 152 / 0 |

Checks executed: source slices match original bytes; every named kind has a captured ontology class; all six Turtle outputs reparse to the intended graph; structural links target retained nodes; the graphs differ across text modes only by ast:text triples. Both source parses reject errors/missing nodes in the probe.

These tiny ASCII examples do not establish Unicode offset conversion, all syntax/field edge cases, freshness enforcement, or production performance. Unicode/literal escaping and identity sensitivity have a separate control script. In-graph document binding is now dcterms:source (`http://purl.org/dc/terms/source`), whose object is the same logical URI used in identity construction. Each node's single expected source IRI is asserted after Turtle readback. The manifest is retained for source/digest/profile receipts but is not necessary to query the document URI. A source URI is not an immutable-content guarantee or permission to fetch it.

## Reproduction

From this directory:

```sh
cargo run --locked --quiet --manifest-path probe/Cargo.toml > observed.json
# Python environment with rdflib==7.6.0:
python generate.py
```

RDF term serialization uses RDFLib escaping and a fixed triple order; an independent Turtle parser readback verifies the syntax. This is a reference output format, not a requirement that the production writer globally sort or buffer its graph. Future Rust output must match the expected RDF graph; a separate repeated-run test establishes deterministic bytes for its own serializer.
