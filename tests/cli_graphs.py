"""Independent RDFLib readback of real CLI output; run after cargo build."""
from pathlib import Path
import os
import subprocess
import tempfile
from rdflib import Graph, Namespace, URIRef, RDF

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get('TRLS_BIN', ROOT / 'target/debug/trls'))
AST = Namespace('https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/')
DC = Namespace('http://purl.org/dc/terms/')


def run(args, source=None):
    return subprocess.run([str(BIN), *map(str, args)], input=source, capture_output=True)


def main():
    unsupported = run(['--language', 'go', '--document-uri', 'urn:x', '--text', 'none', '-'], b'package p\nvar s = "\\xff"\n')
    assert unsupported.returncode == 0 and b'unsupported' in unsupported.stderr
    assert not list(Graph().parse(data=unsupported.stdout, format='turtle').objects(None, RDF.value))
    for ext, language in [('ts', 'typescript'), ('go', 'go')]:
        path = ROOT / f'docs/reference/ontology-linter-examples/example.{ext}'
        uri = f'urn:example:loan.{ext}'
        file = run(['--document-uri', uri, path])
        stdin = run(['--language', language, '--document-uri', uri, '-'], path.read_bytes())
        assert file.returncode == stdin.returncode == 0, (file.stderr, stdin.stderr)
        assert file.stdout == stdin.stdout and file.stdout
        assert not file.stderr and not stdin.stderr
        graph = Graph().parse(data=file.stdout, format='turtle')
        expected = Graph().parse(ROOT / f'docs/reference/ontology-linter-examples/{language}.all.ttl')
        assert set(graph) == set(expected)
        for n in graph.subjects(RDF.type, AST.Node):
            assert list(graph.objects(n, DC.source)) == [URIRef(uri)]
    for args, source, code in [
        ([], None, 2), (['-', '--language', 'go'], b'', 2),
        (['--language', 'rust', '--document-uri', 'urn:x', '-'], b'', 2),
        (['--language', 'go', '--document-uri', 'relative', '-'], b'', 2),
        (['--language', 'go', '--document-uri', 'urn:x', '-'], b'\xff', 2),
        (['--language', 'typescript', '--document-uri', 'urn:x', '-'], b'function f( {', 3),
        (['missing.go'], None, 2),
    ]:
        result = run(args, source)
        assert result.returncode == code and not result.stdout and result.stderr, result
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as temp:
        root = Path(temp)
        (root/'real/sub').mkdir(parents=True)
        (root/'link').symlink_to('real/sub')
        (root/'real/file.ts').write_bytes(b'const actual = 1;')
        (root/'file.ts').write_bytes(b'const wrong = 2;')
        path = str(root) + '/link/../file.ts'
        result = run([path])
        assert result.returncode == 0, result.stderr
        graph = Graph().parse(data=result.stdout, format='turtle')
        assert URIRef('file://' + path) in set(graph.objects(None, DC.source))
        assert any(str(t) == 'const actual = 1;' for t in graph.objects(None, AST.text))
        assert not any('wrong' in str(t) for t in graph.objects(None, AST.text))
    with open('/dev/full', 'wb') as sink:
        result = subprocess.run([str(BIN), str(ROOT/'docs/reference/ontology-linter-examples/example.go')], stdout=sink, stderr=subprocess.PIPE)
        assert result.returncode == 4 and result.stderr, result
    print('PASS: independent TS/Go graphs, file/stdin equivalence, strict failures, symlink/.. lookup, stdout failure')


if __name__ == '__main__':
    main()
