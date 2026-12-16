"""Explicit ordinary-string coverage matrix; real CLI and independent RDF readback."""
from pathlib import Path
from collections import Counter
import json
import os
import subprocess
from rdflib import Graph, Namespace, RDF, Literal, XSD, URIRef

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get('TRLS_BIN', ROOT / 'target/debug/trls'))
AST = Namespace('https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/')
DC = Namespace('http://purl.org/dc/terms/')

# Each row is a documented supported value or deliberately unavailable value.
CASES = [
    ('ts-empty-single', 'typescript', "''", ''),
    ('ts-empty-double', 'typescript', '""', ''),
    ('ts-simple', 'typescript', r'''"\b\f\n\r\t\v\0\\\"\'"''', '\b\f\n\r\t\v\0\\"\''),
    ('ts-identity', 'typescript', r'"\z\a"', 'za'),
    ('ts-hex-latin1', 'typescript', r'"\x00\x7f\xff"', '\0\x7fÿ'),
    ('ts-fixed-unicode', 'typescript', r'"\u0000\u03bb\uD83D\uDE00"', '\0λ😀'),
    ('ts-braced', 'typescript', r'"\u{0}\u{1F680}\u{10FFFF}"', '\0🚀\U0010ffff'),
    ('ts-braced-leading-zeros', 'typescript', r'"\u{000000000041}"', 'A'),
    ('ts-raw-separators', 'typescript', '"a\u2028b\u2029c"', 'a\u2028b\u2029c'),
    ('ts-raw-unicode', 'typescript', "'λ😀e\u0301'", 'λ😀e\u0301'),
    ('ts-continue-lf', 'typescript', '"a\\\nb"', 'ab'),
    ('ts-continue-crlf', 'typescript', '"a\\\r\nb"', 'ab'),
    ('ts-continue-cr', 'typescript', '"a\\\rb"', 'ab'),
    ('ts-continue-ls', 'typescript', '"a\\\u2028b"', 'ab'),
    ('ts-continue-ps', 'typescript', '"a\\\u2029b"', 'ab'),
    ('ts-high-surrogate', 'typescript', r'"\uD800"', None),
    ('ts-low-surrogate', 'typescript', r'"\uDC00"', None),
    ('ts-octal', 'typescript', r'"\141"', None),
    ('ts-numeric-8', 'typescript', r'"\8"', None),
    ('ts-null-digit', 'typescript', r'"\01"', None),
    ('go-empty', 'go', '""', ''),
    ('go-simple', 'go', r'"\a\b\f\n\r\t\v\\\""', '\a\b\f\n\r\t\v\\"'),
    ('go-byte-octal', 'go', r'"\000\177\141"', '\0\x7fa'),
    ('go-byte-hex-utf8', 'go', r'"\xf0\x9f\x98\x80"', '😀'),
    ('go-unicode', 'go', r'"\u03bb\U0001F680\U0010FFFF"', 'λ🚀\U0010ffff'),
    ('go-raw-empty', 'go', '``', ''),
    ('go-raw-cr', 'go', '`a\r\nb\rc\\n😀`', 'a\nbc\\n😀'),
    ('go-interpreted-cr', 'go', '"a\rb"', 'a\rb'),
    ('go-nonutf8-hex', 'go', r'"\xff"', None),
    ('go-nonutf8-octal', 'go', r'"\377"', None),
    ('go-octal-overflow', 'go', r'"\777"', None),
    ('go-surrogate', 'go', r'"\uD800"', None),
    ('go-out-of-range', 'go', r'"\U00110000"', None),
    ('go-illegal-quote', 'go', r'''"\'"''', None),
]


def invoke(language, source, mode):
    return subprocess.run([str(BIN), '--language', language, '--document-uri', 'urn:test:decoder-matrix', '--text', mode, '-'], input=source.encode(), capture_output=True, timeout=20)


def main():
    for name, language, lexeme, expected in CASES:
        source = f'const value = {lexeme};\n' if language == 'typescript' else f'package p\nvar value = {lexeme}\n'
        previous = None
        for mode in ['all', 'leaves', 'none']:
            result = invoke(language, source, mode)
            assert result.returncode == 0, (name, mode, result.stderr)
            graph = Graph().parse(data=result.stdout, format='turtle')
            values = list(graph.objects(None, RDF.value))
            if expected is None:
                assert values == [] and b'unsupported' in result.stderr, (name, values, result.stderr)
            else:
                assert not result.stderr, (name, result.stderr)
                assert values == [Literal(expected)], (name, values, expected)
                node = next(graph.subjects(RDF.value, Literal(expected)))
                assert list(graph.objects(node, DC.source)) == [URIRef('urn:test:decoder-matrix')]
                assert (node, RDF.type, AST.Node) in graph
                assert isinstance(values[0], Literal) and values[0].datatype in [None, XSD.string]
                if mode == 'all':
                    assert (node, AST.text, Literal(lexeme)) in graph
            nontext = {t for t in graph if t[1] != AST.text}
            if previous is not None:
                assert previous == nontext, (name, mode)
            previous = nontext
            if mode == 'none':
                assert not list(graph.objects(None, AST.text))
    # Composite nodes have no final decoded value; literal children keep their own values.
    for language, source, expected, warns in [
        ('typescript', 'const v = `plain`; const w = `hello ${name}`;', [], True),
        ('typescript', 'const v = "a" + "b"; const w = name;', ['a', 'b'], False),
        ('go', 'package p\nvar s = "a" + "b"\nvar x = name\n', ['a', 'b'], False),
    ]:
        for mode in ['all', 'leaves', 'none']:
            result = invoke(language, source, mode)
            assert result.returncode == 0, result.stderr
            graph = Graph().parse(data=result.stdout, format='turtle')
            assert Counter(map(str, graph.objects(None, RDF.value))) == Counter(expected)
            assert (b'unsupported' in result.stderr) == warns
            for node, value in graph.subject_objects(RDF.value):
                assert str(next(graph.objects(node, AST.type))) in ['string', 'interpreted_string_literal']
    print(f'PASS: {len(CASES)} named decoder cases plus computed/template exclusions, every text mode')


if __name__ == '__main__':
    main()
