"""Real directory CLI invocations, independently parsed with RDFLib."""
import os
from pathlib import Path
import subprocess
import tempfile
from rdflib import Graph, Namespace, RDF, URIRef, Literal

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get('TRLS_BIN', ROOT / 'target/debug/trls'))
AST = Namespace('https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/')
DC = Namespace('http://purl.org/dc/terms/')


def run(*args):
    return subprocess.run([str(BIN), *map(str, args)], capture_output=True, timeout=20)


def test_recursive_mixed_sources():
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as temp:
        directory = Path(temp) / 'mixed sources'
        (directory / 'nested/deep').mkdir(parents=True)
        (directory / '.hidden').mkdir()
        sources = {
            directory / 'z.go': b'package p\nfunc Named() string { return "go\\nvalue" }\n',
            directory / 'nested/a.ts': b'function named() { return ""; }\n',
            directory / 'nested/deep/extra.d.ts': b'declare const extra: string;\n',
            directory / '.hidden/b.ts': b'const hidden = "hidden";\n',
        }
        # Deliberately create files out of sorted order.
        for path, source in sources.items():
            path.write_bytes(source)
        for name in ['bad.tsx', 'bad.js', 'bad.txt', 'bad.TS', 'no-extension']:
            (directory / name).write_bytes(b'not valid source {{{')
        invariant = None
        for mode in ['all', 'leaves', 'none']:
            result = run('--text', mode, directory)
            assert result.returncode == 0 and not result.stderr, result.stderr
            graph = Graph().parse(data=result.stdout, format='turtle')
            expected, chunks = set(), []
            for path in sorted(sources):
                single = run('--text', mode, path)
                assert single.returncode == 0 and not single.stderr, single.stderr
                expected.update(Graph().parse(data=single.stdout, format='turtle'))
                chunks.append(single.stdout)
            assert set(graph) == expected, 'Directory graph differs from union of individual files'
            assert result.stdout == b''.join(chunks), 'File order must be deterministic'
            assert set(graph.objects(None, DC.source)) == {URIRef(p.as_uri()) for p in sources}
            for node in graph.subjects(RDF.type, AST.Node):
                assert len(list(graph.objects(node, DC.source))) == 1
            assert {Literal(''), Literal('go\nvalue'), Literal('hidden')} <= set(graph.objects(None, RDF.value))
            no_text = {t for t in graph if t[1] != AST.text}
            if invariant is not None:
                assert no_text == invariant
            invariant = no_text
            if mode == 'none':
                assert not list(graph.objects(None, AST.text))
            assert run('--text', mode, directory).stdout == result.stdout


def test_symlink_file_identity_and_directory_loops():
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as temp:
        root = Path(temp)
        directory = root / 'sources'
        directory.mkdir()
        (root / 'target.ts').write_bytes(b'const linked = "linked";\n')
        (root / 'outside').mkdir()
        (root / 'outside/bad.go').write_bytes(b'not valid go {{{')
        linked = directory / 'link.ts'
        linked.symlink_to(root / 'target.ts')
        (directory / 'loop.ts').symlink_to(directory, target_is_directory=True)
        (directory / 'outside.go').symlink_to(root / 'outside', target_is_directory=True)
        result = run('--text', 'none', directory)
        assert result.returncode == 0 and not result.stderr, result.stderr
        graph = Graph().parse(data=result.stdout, format='turtle')
        assert set(graph.objects(None, DC.source)) == {URIRef(linked.as_uri())}
        assert list(graph.objects(None, RDF.value)) == [Literal('linked')]
        # An explicitly selected directory symlink is a logical root, not a child to follow.
        alias = root / 'alias'
        alias.symlink_to(directory, target_is_directory=True)
        result = run('--text', 'none', alias)
        assert result.returncode == 0, result.stderr
        graph = Graph().parse(data=result.stdout, format='turtle')
        assert set(graph.objects(None, DC.source)) == {URIRef((alias / 'link.ts').as_uri())}


def test_strict_directory_failures_and_empty_tree():
    with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR']) as temp:
        directory = Path(temp) / 'directory.tsx'
        directory.mkdir()
        empty = run(directory)
        assert empty.returncode == 0 and not empty.stdout and not empty.stderr
        assert len(Graph().parse(data=empty.stdout, format='turtle')) == 0
        (directory / 'a.ts').write_bytes(b'const good = "ok";\n')
        for bad, code in [(b'function broken() {', 3), (b'\xff', 2)]:
            path = directory / 'z.ts'
            path.write_bytes(bad)
            result = run(directory)
            assert result.returncode == code and not result.stdout, result
            assert b'z.ts' in result.stderr, result.stderr
            path.unlink()
        broken = directory / 'z.go'
        broken.symlink_to(directory / 'missing.go')
        result = run(directory)
        assert result.returncode == 2 and not result.stdout and b'z.go' in result.stderr
        broken.unlink()
        for options in [('--language', 'go'), ('--document-uri', 'urn:one-source')]:
            result = run(*options, directory)
            assert result.returncode == 2 and not result.stdout and result.stderr
        with open('/dev/full', 'wb') as sink:
            result = subprocess.run([str(BIN), str(directory)], stdout=sink, stderr=subprocess.PIPE, timeout=20)
            assert result.returncode == 4 and result.stderr


def main():
    test_recursive_mixed_sources()
    test_symlink_file_identity_and_directory_loops()
    test_strict_directory_failures_and_empty_tree()
    print('PASS: recursive TS/Go directory, sorted union, per-file identities, all text modes, symlink controls, empty tree, strict failures and stdout failure')


if __name__ == '__main__':
    main()
