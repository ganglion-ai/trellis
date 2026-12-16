# AGENTS.md

Trellis (`trls`) extracts TypeScript and Go source code into deterministic W3C Turtle RDF using pinned Tree-sitter grammars.

## Engineering Invariants

- **Pinned Grammars & Dependencies:** Preserve exact Tree-sitter, grammar, `oxrdf`, and `oxttl` version pins in `Cargo.toml`, `Cargo.lock`, and `vocab/dependency-receipt.json`. Any grammar change alters snapshot identity hashes.
- **Verified Vocabulary Only:** Emit only verified Repolex core/language predicates and standard RDF/DCTerms terms (`vocab/core.ttl`, `docs/reference/ontology-linter-grammar-compatibility/inputs/{typescript,go}.ttl`). Never invent undeclared predicates.
- **Bounded Lexical Profile:** Keep general `ast:text` as exact unescaped source slices, native field conveniences as exact source lexemes, and decoded ordinary string literals strictly aligned with `docs/LEXICAL_PROFILE.md` (`rdf:value xsd:string`). Unsupported literal forms must omit `rdf:value` and emit a warning—never synthesize placeholders or empty strings.
- **Fail-Closed Extraction:** Reject syntax `ERROR` nodes and `MISSING` nodes (including anonymous ones) before emitting RDF on stdout. Keep CLI diagnostics on `stderr`.
- **Verification Before Completion:** Work test-first and verify changes end-to-end with `.venv/bin/python scripts/verify.py` (which runs `cargo build`, `cargo test --locked`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, debug/release RDFLib CLI integration suites, and `tests/verify_provenance.py`).
