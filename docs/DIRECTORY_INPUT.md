# Directory input specification

## Scope

Supports passing a directory folder as a source location, walking the file tree and parsing all files with supported extensions (`.ts` and `.go`), alongside single-file and stdin CLI inputs. Does not include project-wide symbol resolution, SHACL evaluation, or LSP integration.

## Directory CLI behavior

    trls --text none /path/to/project > project.ttl

- Recursively select regular files with exact, case-sensitive `.ts` and `.go` extensions, including `.d.ts`. `.tsx`, `.js`, uppercase variants and extensionless files are not supported and are skipped during directory discovery. An explicitly supplied `.tsx` file remains an error.
- Include hidden directories, vendor folders and dependency folders; no implicit gitignore, filename or repository exclusions. This is intentionally all supported files. Generated supported files can therefore fail strict parsing just like any other input.
- Sort discovered logical paths deterministically using Rust path ordering before parsing. The emitted graph is the union of each file's existing single-file graph, with independent logical file URIs, document-scoped snapshot identities and source links. This does not perform project-wide symbol resolution or attach files to a new RDF project entity.
- Preserve original logical paths and actual OS lookup, including symlink/.. semantics. No canonicalization or dot-segment collapse.
- An explicitly selected symlink to a directory may serve as the logical root. Do not recurse into nested symlinked directories, preventing directory-link loops and unintended subtree traversal. Supported symlinked regular files are parsed through their logical link paths, even if their targets are outside the root. Broken supported file symlinks fail discovery. Unsupported-extension symlinks and non-regular filesystem entries are skipped. This is a traversal policy, not a filesystem security sandbox or race-proof snapshot.
- Infer the grammar separately for every selected file. Reject directory invocations with `--language` or `--document-uri`: a single override would either misparse mixed languages or collapse independent document identities. Those options retain existing single-file/stdin semantics.
- Honor all/leaves/none for every file; lexical facts and decoded rdf:value persist independently of snippets.
- Emit one Turtle graph, not a named dataset. Each document is serialized with the existing RDF serializer; complete chunks are combined in sorted order. Turtle permits repeated prefix declarations/rebinding, so both native language namespaces remain correct on independent readback.
- Empty/no-supported-file trees succeed with empty stdout (the empty RDF graph).
- Read/validate all selected files before writing any RDF to stdout. Unreadable directories/files, invalid UTF-8 or strict parse/extraction failures fail the whole invocation; do not silently skip a failing supported source. Existing exit codes apply: input/read 2, parse/extraction 3, output 4.
- The current implementation buffers serialized directory output in memory to guarantee no RDF on pre-output failures. Very large trees with default text=all may require substantial memory; no bounded-memory or atomic filesystem snapshot claim. Output-write failures may still leave partial output and must be discarded.

## Verification

`tests/directory_cli.py` runs the actual binary and independently parses output with RDFLib. It checks mixed nested TS/Go, hidden folders, extension filtering, deterministic sorted bytes, graph equality against single-file runs, per-file identities, lexical values in every text mode, file symlinks, skipped directory-link cycles, logical directory aliases, empty roots, late syntax/UTF-8 failures with empty stdout, broken supported links, rejected directory overrides and /dev/full output failure. Existing single-file tests remain regression gates.

    cargo build --locked
    .venv/bin/python tests/directory_cli.py
    cargo build --release --locked
    TRLS_BIN="$PWD/target/release/trls" .venv/bin/python tests/directory_cli.py

Directory behavior is covered by `tests/directory_cli.py` and the standalone `trls` verification suite.
