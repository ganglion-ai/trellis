"""Identity and RDF-literal controls for the documentation examples only."""
import hashlib
import json
from pathlib import Path
from rdflib import Graph, URIRef, Literal
from generate import encoded, sha
ROOT = Path(__file__).resolve().parent
manifest = json.loads((ROOT/'manifest.json').read_text())
checks = 0
for language,row in manifest.items():
    parts = row['identity_input']
    assert sha(encoded(parts)) == row['snapshot_sha256']; checks += 1
    for index in [1,2,3,4]:
        changed = list(parts); changed[index] += '-changed'
        assert sha(encoded(changed)) != row['snapshot_sha256']; checks += 1
    assert encoded(['ab','c']) != encoded(['a','bc']); checks += 1
    for profile in row['profiles'].values():
        data = (ROOT/profile['path']).read_bytes()
        assert sha(data) == profile['sha256']; checks += 1
    source = (ROOT/('example.ts' if language=='typescript' else 'example.go')).read_bytes()
    assert sha(source) == row['source_sha256']; checks += 1
    assert sha(source+b'\n') != sha(source); checks += 1
value = 'quote " slash \\ tab\t CRLF\r\n λ 😀'
s,p = URIRef('urn:example:s'), URIRef('urn:example:p')
serialized = f'{s.n3()} {p.n3()} {Literal(value).n3()} .'
assert Graph().parse(data=serialized,format='turtle').value(s,p).toPython() == value
checks += 1
print(f'PASS: {checks} identity/receipt/literal control assertions')
print('LIMIT: literal round trip is not a Unicode source-position test')
