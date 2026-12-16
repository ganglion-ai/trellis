"""Verify the bounded compatibility findings; does not certify an RDF emitter."""
import json
import hashlib
from pathlib import Path
ROOT = Path(__file__).resolve().parent
for receipt in json.loads((ROOT / 'acquisition.json').read_text()):
    data = (ROOT / receipt['path']).read_bytes()
    assert hashlib.sha256(data).hexdigest() == receipt['sha256']
    assert len(data) == receipt['bytes']
summary = json.loads((ROOT / 'comparison.json').read_text())
for language, row in summary.items():
    for key in ['visible_named_missing_classes', 'ontology_classes_not_runtime_named',
                'node_id_mismatches', 'field_id_mismatches', 'fields_without_direct_fieldId',
                'sample_named_missing_classes', 'sample_fields_missing_properties']:
        assert not row[key], (language, key, row[key])
    for key, actual in [('ontology_abi','abi'), ('ontology_node_kind_count','runtime_node_ids'),
                        ('ontology_field_count','runtime_fields')]:
        assert row[key] == [row[actual]], (language, key)
    assert not row['sample_has_error']
    print(language, {k: row[k] for k in ['abi','ontology_classes','runtime_node_ids',
          'runtime_fields','sample_nodes','fields_without_object_property','fields_with_literal_property']})
    print('Static abstract entries absent from ontology:', row['static_named_missing_classes'])
    print('Anonymous spellings without class:', len(row['anonymous_visible_without_class']))
print('PASS: named-node/field inventories, IDs, ABI/count metadata, and parsed sample coverage')
print('LIMIT: anonymous classes, abstract entries, and isSupertype annotations are not full-CST compatibility')
