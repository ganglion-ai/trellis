"""Compare actual Rust grammar introspection with published Repolex RDF.

This is a compatibility probe, not a source-to-RDF implementation.
Run using a Python environment providing rdflib; pass --probe-dir containing
Cargo.toml, Cargo.lock, src/main.rs and inventory.json from the Rust probe.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import urllib.request
from rdflib import Graph, Namespace, RDF, OWL, URIRef

ROOT = Path(__file__).resolve().parent
BASE = 'https://repolex.ai/ontology/extracts/tree-sitter/tree-sitter/v0.25/'

def digest(data):
    return hashlib.sha256(data).hexdigest()

def acquire(url, name):
    dest = ROOT / 'inputs' / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    if not dest.exists():
        dest.write_bytes(urllib.request.urlopen(url, timeout=45).read())
    data = dest.read_bytes()
    return dest, {'url': url, 'path': str(dest.relative_to(ROOT)), 'sha256': digest(data), 'bytes': len(data)}

def main():
    args = argparse.ArgumentParser()
    args.add_argument('--probe-dir', type=Path, required=True)
    p = args.parse_args()
    for rel in ['Cargo.toml', 'Cargo.lock', 'src/main.rs', 'inventory.json']:
        dst = ROOT / 'probe' / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        if (p.probe_dir / rel).resolve() != dst.resolve():
            shutil.copyfile(p.probe_dir / rel, dst)
    inventories = json.loads((ROOT/'probe/inventory.json').read_text())
    summary = {}
    receipts = []
    for lang, inv in inventories.items():
        path, receipt = acquire(BASE + f'lang/{lang}.ttl', f'{lang}.ttl')
        receipts.append(receipt)
        g = Graph().parse(path, format='turtle')
        ns = Namespace(BASE + f'lang/{lang}/')
        def local(s):
            return str(s)[len(str(ns)):]
        classes = {local(s) for s in g.subjects(RDF.type, OWL.Class) if str(s).startswith(str(ns))}
        props = {local(s) for typ in [OWL.ObjectProperty, OWL.DatatypeProperty]
                 for s in g.subjects(RDF.type, typ) if str(s).startswith(str(ns))}
        field_ids = {local(s): sorted(int(v) for v in g.objects(s, ns.fieldId))
                     for s in set(g.subjects(ns.fieldId, None))}
        node_ids = {local(s): sorted(int(v) for v in g.objects(s, ns.nodeTypeId))
                    for s in set(g.subjects(ns.nodeTypeId, None))}
        visible_named = {n['name'] for n in inv['nodes'] if n['visible'] and n['named']}
        static_named = {n['type'] for n in inv['node_types'] if n['named']}
        all_named = {n['name'] for n in inv['nodes'] if n['named']}
        fields = {f['name']:f['id'] for f in inv['fields']}
        id_mismatches = []
        for name, expected in node_ids.items():
            actual = sorted(n['id'] for n in inv['nodes'] if n['name'] == name and n['named'])
            if actual != expected:
                id_mismatches.append({'name':name,'ontology_ids':expected,'runtime_ids':actual})
        field_mismatches = [{'property':name,'ontology_ids':ids,'runtime_id':fields.get(name.removeprefix('field_'))}
                            for name,ids in field_ids.items() if ids != [fields.get(name.removeprefix('field_'))]]
        covered_fields = {name.removeprefix('field_') for name in field_ids}
        fields_no_direct = sorted(set(fields)-covered_fields)
        summary[lang] = {
            'sample_nodes':len(inv['sample_nodes']),
            'sample_has_error':inv['sample_has_error'],
            'sample_named_missing_classes':sorted({n['kind'] for n in inv['sample_nodes'] if n['named']}-classes),
            'sample_fields_missing_properties':sorted({f for n in inv['sample_nodes'] for f in n['fields']}-covered_fields),
            'abi':inv['abi'],
            'ontology_abi':[int(v) for v in g.objects(URIRef(str(ns)), ns.abiVersion)],
            'ontology_node_kind_count':[int(v) for v in g.objects(URIRef(str(ns)), ns.nodeKindCount)],
            'ontology_field_count':[int(v) for v in g.objects(URIRef(str(ns)), ns.fieldCount)],
            'runtime_supertypes':sorted({n['name'] for n in inv['nodes'] if n['supertype']}),
            'ontology_isSupertype_true':sorted(local(s) for s,v in g.subject_objects(ns.isSupertype) if bool(v.toPython())),
            'fields_without_object_property':sorted(name for name in fields if (ns['field_'+name],RDF.type,OWL.ObjectProperty) not in g),
            'fields_with_literal_property':sorted(name for name in fields if (ns[name],RDF.type,OWL.DatatypeProperty) in g),
            'ontology_triples':len(g), 'ontology_classes':len(classes),
            'runtime_node_ids':len(inv['nodes']), 'runtime_visible_named_names':len(visible_named),
            'static_named_names':len(static_named), 'runtime_fields':len(fields),
            'visible_named_missing_classes':sorted(visible_named-classes),
            'static_named_missing_classes':sorted(static_named-classes),
            'ontology_classes_not_runtime_named':sorted(classes-all_named),
            'anonymous_visible':sorted({n['name'] for n in inv['nodes'] if n['visible'] and not n['named']}),
            'anonymous_visible_without_class':sorted({n['name'] for n in inv['nodes'] if n['visible'] and not n['named']}-classes),
            'node_id_mismatches':id_mismatches,'field_id_mismatches':field_mismatches,
            'fields_without_direct_fieldId':fields_no_direct,
            'field_candidates':{name:sorted(x for x in props if name in x) for name in fields_no_direct},
            'object_properties':sorted(local(s) for s in g.subjects(RDF.type,OWL.ObjectProperty)),
            'datatype_properties':sorted(local(s) for s in g.subjects(RDF.type,OWL.DatatypeProperty)),
            'all_classes':sorted(classes), 'all_field_ids':field_ids,
        }
    (ROOT/'comparison.json').write_text(json.dumps(summary,indent=2)+'\n')
    (ROOT/'acquisition.json').write_text(json.dumps(receipts,indent=2)+'\n')
    for lang,s in summary.items():
        print(lang,json.dumps({k:v for k,v in s.items() if k not in ['anonymous_visible','anonymous_visible_without_class','object_properties','datatype_properties','all_classes','all_field_ids','node_id_mismatches','field_id_mismatches']},indent=2))
        print('node_id_mismatches',len(s['node_id_mismatches']),s['node_id_mismatches'][:8])
        print('field_id_mismatches',len(s['field_id_mismatches']),s['field_id_mismatches'][:8])
        print('anonymous_without_class',len(s['anonymous_visible_without_class']))

if __name__ == '__main__':
    main()
