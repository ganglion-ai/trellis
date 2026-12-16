"""Acceptance hardening against the actual trls CLI and independent RDFLib parsing."""
import os
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from rdflib import Graph, Namespace, RDF, URIRef


ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("TRLS_BIN", ROOT / "target/debug/trls"))
AST = Namespace("https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/")
DC = Namespace("http://purl.org/dc/terms/")


def run(args, source=None, **kwargs):
    return subprocess.run(
        [str(BIN), *map(str, args)], input=source, capture_output=True, timeout=20, **kwargs
    )


def parse(output):
    return Graph().parse(data=output, format="turtle")


def node_ids(graph):
    return {node for node in graph.subjects(RDF.type, AST.Node)}


def non_text(graph):
    return {triple for triple in graph if triple[1] != AST.text}


def assert_failure(args, source=None, code=2):
    result = run(args, source)
    assert result.returncode == code and not result.stdout and result.stderr, (
        args,
        result.returncode,
        result.stdout,
        result.stderr,
    )


def test_file_stdin_and_logical_paths_in_every_mode():
    source = b'const value = "ok";\r\n'
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as temp:
        root = Path(temp)
        (root / "real/sub").mkdir(parents=True)
        (root / "link").symlink_to("real/sub")
        (root / "real/file.ts").write_bytes(source)
        (root / "file.ts").write_bytes(b'const value = "wrong";\n')
        logical = str(root) + "/link/../file.ts"
        uri = "urn:acceptance:logical"
        for mode in ("all", "leaves", "none"):
            file = run(["--document-uri", uri, "--text", mode, logical])
            stdin = run(["--language", "typescript", "--document-uri", uri, "--text", mode, "-"], source)
            assert file.returncode == stdin.returncode == 0 and not file.stderr and not stdin.stderr
            assert file.stdout == stdin.stdout
            graph = parse(file.stdout)
            assert set(graph.objects(None, DC.source)) == {URIRef(uri)}
            assert any(str(text) == 'const value = "ok";\r\n' for text in graph.objects(None, AST.text)) if mode == "all" else True
            assert not any("wrong" in str(text) for text in graph.objects(None, AST.text))
        # Unix filename bytes must be escaped in the logical file URI, not decoded or normalized.
        byte_name = os.fsencode(temp) + b"/odd-\xff.ts"
        with open(byte_name, "wb") as handle:
            handle.write(source)
        expected_uri = "file://" + os.fsdecode(os.fsencode(temp)).replace("%", "%25") + "/odd-%FF.ts"
        # The temporary directory itself is ASCII in the normal test environment; this avoids
        # treating arbitrary filename bytes as Unicode while still checking the non-UTF-8 leaf.
        for mode in ("all", "leaves", "none"):
            result = subprocess.run(
                [os.fsencode(BIN), b"--text", mode.encode(), byte_name],
                capture_output=True,
                timeout=20,
            )
            assert result.returncode == 0 and not result.stderr, result.stderr
            graph = parse(result.stdout)
            assert URIRef(expected_uri) in set(graph.objects(None, DC.source))


def test_cli_errors_and_diagnostics_stay_off_stdout():
    help_result = run(["--help"])
    assert help_result.returncode == 0 and not help_result.stdout and b"Usage:" in help_result.stderr
    duplicates = [
        (["--language", "go", "--language", "typescript", "--document-uri", "urn:x", "-"], b"package p\n"),
        (["--language", "go", "--document-uri", "urn:one", "--document-uri", "urn:two", "-"], b"package p\n"),
        (["--language", "go", "--document-uri", "urn:x", "--text", "all", "--text", "none", "-"], b"package p\n"),
    ]
    for args, source in duplicates:
        result = run(args, source)
        assert result.returncode == 2 and not result.stdout and b"duplicate" in result.stderr, result.stderr
    assert_failure(["--language", "go", "--document-uri", "relative", "-"], b"package p\n")
    assert_failure(["--language", "go", "--document-uri", "/not-an-iri", "-"], b"package p\n")
    assert_failure(["--language", "go", "--document-uri", "http://[bad", "-"], b"package p\n")
    assert_failure(["--language", "rust", "--document-uri", "urn:x", "-"], b"")
    assert_failure(["--language", "go", "--document-uri", "urn:x", "-"], b"\xff")
    assert_failure(["--language", "go", "--document-uri", "urn:x", "--text", "bad", "-"])
    assert_failure(["--language", "go", "--document-uri", "urn:x", "--unknown", "-"])
    assert_failure(["--document-uri", "urn:x", "-"], b"package p\n")
    assert_failure(["--language", "go", "-"], b"package p\n")
    assert_failure(["missing.go"])
    assert_failure(["source.tsx"])
    warning = run(["--language", "go", "--document-uri", "urn:warning", "--text", "none", "-"], b'package p\nvar s = "\\xff"\n')
    assert warning.returncode == 0 and warning.stdout and b"warning" in warning.stderr
    parse(warning.stdout)
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as temp:
        blocked = Path(temp) / "blocked.go"
        blocked.write_bytes(b"package p\n")
        blocked.chmod(0)
        try:
            assert_failure([blocked])
        finally:
            blocked.chmod(0o600)


def test_anonymous_omissions_are_strict_parse_errors():
    # Both inputs create ERROR/MISSING nodes composed primarily of anonymous punctuation.
    for language, source in [
        ("typescript", b"function omitted("),
        ("go", b"package p\nfunc omitted("),
    ]:
        assert_failure(["--language", language, "--document-uri", "urn:parse:" + language, "-"], source, code=3)


def test_rdf_round_trips_and_identity_sensitivity():
    source = 'const cafe = "caf\u00e9";\r\nconst rocket = "😀";\n'.encode()
    decomposed = 'const cafe = "cafe\u0301";\r\nconst rocket = "😀";\n'.encode()
    by_mode = {}
    for mode in ("all", "leaves", "none"):
        result = run(["--language", "typescript", "--document-uri", "urn:identity:one", "--text", mode, "-"], source)
        assert result.returncode == 0 and not result.stderr
        graph = parse(result.stdout)
        by_mode[mode] = graph
        assert any(str(value) == 'const cafe = "café";\r\nconst rocket = "😀";\n' for value in graph.objects(None, AST.text)) if mode == "all" else True
    assert node_ids(by_mode["all"]) == node_ids(by_mode["leaves"]) == node_ids(by_mode["none"])
    assert non_text(by_mode["all"]) == non_text(by_mode["leaves"]) == non_text(by_mode["none"])
    changed_source = parse(run(["--language", "typescript", "--document-uri", "urn:identity:one", "-"], decomposed).stdout)
    changed_document = parse(run(["--language", "typescript", "--document-uri", "urn:identity:two", "-"], source).stdout)
    assert node_ids(by_mode["all"]).isdisjoint(node_ids(changed_source))
    assert node_ids(by_mode["all"]).isdisjoint(node_ids(changed_document))
    assert URIRef("urn:identity:one") in set(by_mode["all"].objects(None, DC.source))
    assert URIRef("urn:identity:two") in set(changed_document.objects(None, DC.source))


def test_closed_stdout_pipe_is_an_output_failure():
    process = subprocess.Popen([str(BIN), "--language", "go", "--document-uri", "urn:pipe", "-"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    assert process.stdin is not None and process.stdout is not None
    process.stdin.write(b"package p\nfunc F() {}\n")
    process.stdin.close()
    process.stdout.close()
    stderr = process.stderr.read() if process.stderr is not None else b""
    assert process.wait(timeout=20) == 4 and stderr, stderr


def test_versioned_identity_vectors_and_adversarial_terms():
    for language, descriptor in [('typescript', 'tree-sitter-typescript@0.23.2:typescript'), ('go', 'tree-sitter-go@0.25.0:go')]:
        for uri in ['urn:identity:é', 'urn:identity:e\u0301', 'https://example.invalid/a%20b?x=%22&y=%5C#frag', 'urn:identity:😀']:
            source = b''  # Valid in both pinned grammars; isolates grammar identity.
            encoded = json.dumps(['source-rdf-snapshot-v1', uri, hashlib.sha256(source).hexdigest(), 'tree-sitter@0.25.10', descriptor], ensure_ascii=False, separators=(',', ':')).encode()
            expected = URIRef('urn:source-rdf:sha256:' + hashlib.sha256(encoded).hexdigest() + ':node:root')
            for mode in ['all', 'leaves', 'none']:
                result = run(['--language', language, '--document-uri', uri, '--text', mode, '-'], source)
                assert result.returncode == 0 and not result.stderr
                graph = parse(result.stdout)
                assert node_ids(graph) == {expected}
                assert set(graph.objects(expected, DC.source)) == {URIRef(uri)}
    raw = 'const s = "\\\"\\\\\\t\\b\\f\\r\\n\\0é😀";\r\n'.encode()
    result = run(['--language', 'typescript', '--document-uri', 'urn:escaping:exact', '-'], raw)
    assert result.returncode == 0 and not result.stderr
    graph = parse(result.stdout)
    assert any(str(t) == raw.decode() for t in graph.objects(None, AST.text))
    assert {str(t) for t in graph.objects(None, RDF.value)} == {'"\\\t\b\f\r\n\0é😀'}


def test_both_languages_file_stdin_unusual_names():
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as temp:
        for language, extension, source in [('go', 'go', b'package p\nvar s = "go"\n'), ('typescript', 'ts', b'const s = "ts";\n')]:
            path = Path(temp) / ('space % # café😀.' + extension)
            path.write_bytes(source)
            for mode in ['all', 'leaves', 'none']:
                file = run(['--text', mode, path])
                stdin = run(['--language', language, '--document-uri', path.as_uri(), '--text', mode, '-'], source)
                assert file.returncode == stdin.returncode == 0 and not file.stderr and not stdin.stderr
                assert file.stdout == stdin.stdout
                assert set(parse(file.stdout).objects(None, DC.source)) == {URIRef(path.as_uri())}


def main():
    test_file_stdin_and_logical_paths_in_every_mode()
    test_cli_errors_and_diagnostics_stay_off_stdout()
    test_anonymous_omissions_are_strict_parse_errors()
    test_rdf_round_trips_and_identity_sensitivity()
    test_closed_stdout_pipe_is_an_output_failure()
    test_versioned_identity_vectors_and_adversarial_terms()
    test_both_languages_file_stdin_unusual_names()
    print("PASS: hardened CLI graph equivalence, strict failures, RDF round trips, identities, and closed pipe")


if __name__ == "__main__":
    main()
