"""Independent RDFLib assertions for broad real TS/Go constructs."""
import os
from pathlib import Path
import subprocess
from rdflib import Graph, Namespace, RDF, Literal, URIRef

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get('TRLS_BIN', ROOT / 'target/debug/trls'))
AST = Namespace('https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/')
DC = Namespace('http://purl.org/dc/terms/')
BASE = 'https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/'


def main():
    for language, extension in [('typescript', 'ts'), ('go', 'go')]:
        path = ROOT / ('tests/fixtures/acceptance-broad.' + extension)
        ns = Namespace(BASE + language + '/')
        previous = None
        for mode in ['all', 'leaves', 'none']:
            result = subprocess.run([str(BIN), '--text', mode, path], capture_output=True, timeout=20)
            assert result.returncode == 0 and not result.stderr, result.stderr
            graph = Graph().parse(data=result.stdout, format='turtle')
            assert set(graph.objects(None, DC.source)) == {URIRef(path.as_uri())}
            assert any(str(v) == 'comment' for v in graph.objects(None, AST.type))
            subjects = set(graph.subjects(RDF.type, AST.Node))
            for _, predicate, value in graph:
                if predicate in [AST.parent, AST.nextSibling] or str(predicate).startswith(str(ns) + 'field_'):
                    assert value in subjects
            if language == 'go':
                repeated_owner = [node for node in subjects if {Literal('first'), Literal('second')} <= set(graph.objects(node, ns.name))]
                assert len(repeated_owner) == 1
                children = list(graph.objects(repeated_owner[0], ns.field_name))
                assert len(children) == 2 and len(set(children)) == 2
                assert {Literal('fmt'), Literal('strings')} <= set(graph.objects(None, RDF.value))
                assert Literal('Println') in graph.objects(None, ns.field)
            else:
                assert Literal('"same"') in graph.objects(None, ns.key)
                assert not any(str(v) == '[read.name]' for v in graph.objects(None, ns.key))
                assert Literal('value') in graph.objects(None, ns.property)
            no_text = {t for t in graph if t[1] != AST.text}
            if previous is not None:
                assert previous == no_text
            previous = no_text
    print('PASS: broad TS/Go independently parsed graphs; actual repeated fields, literal-only fields, imports, computed-key exclusion and all text modes')


if __name__ == '__main__':
    main()
