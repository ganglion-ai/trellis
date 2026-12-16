# Trellis

**Source code to Repolex RDF.** A fast, deterministic Rust library and standalone `trls` CLI that extracts TypeScript and Go concrete syntax trees into W3C Turtle RDF using pinned Tree-sitter grammars.

Trellis accepts a single file, recursive directory tree, or stdin. It is a pure syntax/lexical RDF producer — not a SHACL evaluator, compiler, symbol resolver, or LSP server.

## Install or Build

Download a prebuilt Linux `x86_64` archive from [GitHub Releases](https://github.com/ganglion-ai/trellis/releases) and verify its `SHA256SUMS.txt`, or build from source with Rust 1.87+:

```sh
cargo build --release --locked
```

## CLI Usage

```sh
# Parse a single TypeScript or Go file (default: --text all)
./target/release/trls source.ts > source.ttl

# Omit ast:text triples while retaining CST structure, byte spans, field conveniences, and decoded string values
./target/release/trls --text none source.go > source.ttl

# Recursively parse all .ts and .go files in a directory into one combined RDF graph
./target/release/trls --text none ./project > project.ttl

# Parse from stdin with explicit language and absolute document IRI
./target/release/trls --language typescript --document-uri urn:example:edited.ts --text none - < source.ts
```

### Input Rules

- Accepts exactly one file, directory, or `-` (stdin).
- Stdin requires both `--language typescript|go` and `--document-uri ABSOLUTE_IRI`.
- `.ts` and `.go` infer language automatically; explicit `.tsx` files are rejected.
- Explicit document IRIs are preserved verbatim without normalization and are never fetched. File URIs use an escaped absolute logical path without symlink resolution or `..` collapse.
- Directories recursively include regular `.ts` and `.go` files (including hidden/vendor folders and `.d.ts`) in sorted logical path order, skipping nested directory symlinks and unsupported extensions. See [docs/DIRECTORY_INPUT.md](docs/DIRECTORY_INPUT.md).

### Text Modes & Lexical Extraction

- `--text all` (default): emits exact original source text (`ast:text`) on retained named nodes.
- `--text leaves`: emits `ast:text` only on nodes with zero original CST children.
- `--text none`: omits `ast:text` entirely while preserving CST hierarchy (`ast:type`, `ast:parent`, `ast:nextSibling`), six byte/row/byte-column coordinates, `dcterms:source`, declared field conveniences (`lang:field_*`), and decoded string literals (`rdf:value xsd:string`).

Full lexical rules and tested literal escape coverage are documented in [docs/LEXICAL_PROFILE.md](docs/LEXICAL_PROFILE.md) and [docs/DECODER_MATRIX.md](docs/DECODER_MATRIX.md). Unsupported lexical values are omitted with a stderr/`Report` warning rather than replaced with empty strings or guessed values. For sample outputs across modes, see [examples/review/README.md](examples/review/README.md).

### Validation & Exit Codes

Strict full-tree validation runs before any RDF is written to stdout (including anonymous missing/error nodes). Directory output is buffered in memory until all selected files validate.

- `0`: success (`stdout` contains valid Turtle; warnings go to `stderr`)
- `2`: argument or input error
- `3`: parse or strict extraction error
- `4`: output write error

## Library API

```rust
trellis::emit(bytes, document_iri, language, text_mode, writer) -> Result<Report, Error>
```

Serializes prefixed Turtle via `oxttl`. Grammar and parser dependency pins are bound by `Cargo.lock` and [vocab/dependency-receipt.json](vocab/dependency-receipt.json).

## Verification

Requires Rust (`cargo`, `rustfmt`, `clippy`) and Python 3.12+ with `rdflib==7.6.0`:

```sh
python -m venv .venv
.venv/bin/pip install rdflib==7.6.0
TMPDIR=/tmp .venv/bin/python scripts/verify.py
```

`scripts/verify.py` builds debug and release binaries, runs `cargo test --locked`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, exercises the independent RDFLib CLI test suites (`cli_graphs.py`, `lexical_cli.py`, `directory_cli.py`, `acceptance_cli.py`, `decoder_matrix.py`, `broad_graphs.py`), and checks vocabulary/dependency provenance receipts (`verify_provenance.py`).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
