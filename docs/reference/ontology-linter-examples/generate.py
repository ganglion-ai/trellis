"""Generate and verify documented RDF examples from actual Rust CST observations.

This is a reference fixture generator, not the proposed Rust product CLI.
Requires rdflib==7.6.0. Original source and ontology captures are retained.
"""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, Namespace, RDF, URIRef, Literal, XSD, OWL, DCTERMS
ROOT = Path(__file__).resolve().parent
VOCAB = ROOT.parent / 'ontology-linter-grammar-compatibility/inputs'
AST = Namespace('https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/core/')
BASE = 'https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/lang/'

def sha(data):
    return hashlib.sha256(data).hexdigest()

def encoded(parts):
    return json.dumps(parts, ensure_ascii=False, separators=(',', ':')).encode('utf-8')

def turtle(graph, ns):
    # Serialize RDF terms using RDFLib escaping, in a deliberately fixed order.
    graph.bind('ast', AST, replace=True)
    graph.bind('lang', ns, replace=True)
    graph.bind('rdf', RDF, replace=True)
    graph.bind('xsd', XSD, replace=True)
    graph.bind('dcterms', DCTERMS, replace=True)
    prefixes = '\n'.join(f'@prefix {p}: <{u}> .' for p,u in [('ast',AST),('lang',ns),('rdf',RDF),('xsd',XSD),('dcterms',DCTERMS)])
    return prefixes+'\n\n'+'\n'.join(' '.join(term.n3(graph.namespace_manager) for term in triple)+' .' for triple in sorted(graph, key=lambda t: tuple(str(x) for x in t)))+'\n'

def main():
    observed = json.loads((ROOT/'observed.json').read_text())
    manifest = {}
    for language, observation in observed.items():
        ext = 'ts' if language == 'typescript' else 'go'
        source = observation['source'].encode('utf-8')
        (ROOT/f'example.{ext}').write_bytes(source)
        grammar = 'tree-sitter-typescript@0.23.2:typescript' if language == 'typescript' else 'tree-sitter-go@0.25.0:go'
        uri = f'urn:example:loan.{ext}'
        identity = ['source-rdf-snapshot-v1',uri,sha(source),'tree-sitter@0.25.10',grammar]
        snapshot = sha(encoded(identity))
        ns = Namespace(BASE+language+'/')
        ontology = Graph().parse(VOCAB/f'{language}.ttl',format='turtle')
        named = [n for n in observation['nodes'] if n['named']]
        by_path = {tuple(n['path']):n for n in observation['nodes']}
        def node_iri(path):
            return URIRef(f'urn:source-rdf:sha256:{snapshot}:node:'+('.'.join(map(str,path)) if path else 'root'))
        def parent_path(n):
            p = n['parent']
            while p is not None and not by_path[tuple(p)]['named']:
                p = by_path[tuple(p)]['parent']
            return tuple(p) if p is not None else None
        siblings = {}
        for n in named:
            siblings.setdefault(parent_path(n),[]).append(n)
        profiles = {}
        for mode in ['all','leaves','none']:
            graph = Graph()
            for n in named:
                s = node_iri(n['path'])
                assert (ns[n['kind']],RDF.type,OWL.Class) in ontology, n['kind']
                graph.add((s,RDF.type,AST.Node))
                graph.add((s,RDF.type,ns[n['kind']]))
                graph.add((s,AST.type,Literal(n['kind'])))
                graph.add((s,AST.isNamed,Literal(True)))
                graph.add((s,DCTERMS.source,URIRef(uri)))
                for key,term in [('start_byte','startByte'),('end_byte','endByte'),('start_row','startRow'),('start_column','startColumn'),('end_row','endRow'),('end_column','endColumn')]:
                    graph.add((s,AST[term],Literal(n[key],datatype=XSD.nonNegativeInteger)))
                assert source[n['start_byte']:n['end_byte']].decode('utf-8') == n['text']
                if mode == 'all' or (mode == 'leaves' and n['child_count'] == 0):
                    graph.add((s,AST.text,Literal(n['text'])))
                pp = parent_path(n)
                if pp is not None:
                    graph.add((s,AST.parent,node_iri(pp)))
                # Structural fields refer only to retained immediate children.
                for child in observation['nodes']:
                    if child['parent'] != n['path'] or not child['field']:
                        continue
                    field = child['field']
                    if child['named'] and (ns['field_'+field],RDF.type,OWL.ObjectProperty) in ontology:
                        graph.add((s,ns['field_'+field],node_iri(child['path'])))
                    if child['child_count'] == 0 and (ns[field],RDF.type,OWL.DatatypeProperty) in ontology:
                        graph.add((s,ns[field],Literal(child['text'])))
            for pp,children in siblings.items():
                if pp is not None:
                    for left,right in zip(children,children[1:]):
                        graph.add((node_iri(left['path']),AST.nextSibling,node_iri(right['path'])))
            output = turtle(graph,ns)
            dest = ROOT/f'{language}.{mode}.ttl'
            dest.write_text(output)
            replay = Graph().parse(dest,format='turtle')
            assert set(replay)==set(graph)
            subjects = {node_iri(n['path']) for n in named}
            for subject in subjects:
                assert list(replay.objects(subject,DCTERMS.source)) == [URIRef(uri)]
            for s,p,o in graph:
                if p == AST.parent or p == AST.nextSibling or str(p).startswith(str(ns)+'field_'):
                    assert o in subjects, ('dangling',s,p,o)
            profiles[mode] = {'triples':len(graph),'sha256':sha(output.encode()),'path':dest.name,
                              'text_count':len(list(graph.triples((None,AST.text,None))))}
            profiles[mode]['_graph'] = graph
        stripped = [{t for t in profiles[m]['_graph'] if t[1] != AST.text} for m in profiles]
        assert stripped[0]==stripped[1]==stripped[2]
        for p in profiles.values(): del p['_graph']
        manifest[language] = {'document_uri':uri,'source_sha256':sha(source),
            'identity_input':identity,'identity_utf8_hex':encoded(identity).hex(),'snapshot_sha256':snapshot,
            'named_nodes':len(named),'profiles':profiles,
            'nodes':[{'path':n['path'],'kind':n['kind'],'start':n['start_byte'],'end':n['end_byte'],'field':n['field']} for n in named]}
    (ROOT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    for lang,row in manifest.items():
        print(lang, 'named nodes',row['named_nodes'],'snapshot',row['snapshot_sha256'])
        for mode,p in row['profiles'].items(): print(mode,'triples',p['triples'],'text',p['text_count'])
    print('PASS: Rust-source slices, ontology class coverage, independent Turtle parse round trips, no dangling links, and profile invariance')

if __name__ == '__main__': main()
