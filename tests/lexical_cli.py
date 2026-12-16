"""Independent RDFLib lexical checks against the real CLI in all text modes."""
from collections import Counter
from pathlib import Path
import os
import subprocess
from rdflib import Graph, Namespace, RDF, XSD, Literal, URIRef

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get('TRLS_BIN', ROOT/'target/debug/trls'))
AST = Namespace('https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/')
BASE = 'https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/'
DC = Namespace('http://purl.org/dc/terms/')


def main():
    cases = [
        ('typescript', r'''function useful() { const o = {"quoted\nkey": ''}; return "😀\uD83D\uDE00\u{1F680}\x21"; }''', ['', '😀😀🚀!', 'quoted\nkey']),
        ('go', 'package p\r\nimport "fmt"\r\nfunc Useful() { var a = ""; var b = `raw\r\n😀`; var c = "\\xf0\\x9f\\x98\\x80\\141\\u03bb"; }\r\n', ['fmt', '', 'raw\n😀', '😀aλ']),
    ]
    for language, source, expected in cases:
        previous = None
        ns = Namespace(BASE+language+'/')
        for mode in ['all', 'leaves', 'none']:
            args = [str(BIN), '--language', language, '--document-uri', 'urn:test:lexical/😀', '--text', mode, '-']
            result = subprocess.run(args, input=source.encode(), capture_output=True)
            assert result.returncode == 0 and not result.stderr, result.stderr
            graph = Graph().parse(data=result.stdout, format='turtle')
            assert Counter(map(str, graph.objects(None, RDF.value))) == Counter(expected)
            for node, value in graph.subject_objects(RDF.value):
                assert isinstance(value, Literal)
                assert value.datatype in [None, XSD.string]  # Turtle simple literals are xsd:string.
                assert list(graph.objects(node, RDF.value)) == [value]
                assert list(graph.objects(node, DC.source)) == [URIRef('urn:test:lexical/😀')]
            assert Literal('useful' if language == 'typescript' else 'Useful') in graph.objects(None, ns.name)
            if language == 'go':
                imported = list(graph.objects(None, ns.field_path))
                assert len(imported) == 1
                assert list(graph.objects(imported[0], RDF.value)) == [Literal('fmt')]
            else:
                assert Literal('"quoted\\nkey"') in graph.objects(None, ns.key)
            no_text = {t for t in graph if t[1] != AST.text}
            if previous is not None:
                assert previous == no_text
            previous = no_text
            if mode == 'none':
                assert not list(graph.objects(None, AST.text))
            repeat = subprocess.run(args, input=source.encode(), capture_output=True)
            assert repeat.stdout == result.stdout and repeat.returncode == 0
    for language, source in [('typescript', r'const a = "\ud800"; const b = `value ${x}`;'), ('go', 'package p\nvar a = "\\xff"\n')]:
        result = subprocess.run([str(BIN), '--language', language, '--document-uri', 'urn:unsupported', '--text', 'none', '-'], input=source.encode(), capture_output=True)
        assert result.returncode == 0 and b'unsupported' in result.stderr
        assert not list(Graph().parse(data=result.stdout, format='turtle').objects(None, RDF.value))
    print('PASS: independent decoded strings, empty values, Unicode escapes, CRLF raw strings, native fields and names under all/leaves/none; unsupported values omitted with warnings')


if __name__ == '__main__':
    main()
