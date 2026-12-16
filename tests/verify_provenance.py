"""Verify captured served bytes, parser/serializer pins and checksum receipts."""
import hashlib
import json
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def main():
    compatibility = ROOT / 'docs/reference/ontology-linter-grammar-compatibility'
    for receipt in json.loads((compatibility / 'acquisition.json').read_text()):
        data = (compatibility / receipt['path']).read_bytes()
        assert len(data) == receipt['bytes']
        assert hashlib.sha256(data).hexdigest() == receipt['sha256'], receipt['path']
    receipt = json.loads((ROOT / 'vocab/acquisition.json').read_text())
    core = (ROOT / 'vocab/core.ttl').read_bytes()
    assert len(core) == receipt['bytes'] and hashlib.sha256(core).hexdigest() == receipt['sha256']
    manifest = tomllib.loads((ROOT / 'Cargo.toml').read_text())
    lock = tomllib.loads((ROOT / 'Cargo.lock').read_text())
    locked = {p['name']: p for p in lock['package']}
    pins = {'tree-sitter': '0.25.10', 'tree-sitter-typescript': '0.23.2', 'tree-sitter-go': '0.25.0', 'oxrdf': '0.3.5', 'oxttl': '0.2.5'}
    receipts = {p['name']: p for p in json.loads((ROOT / 'vocab/dependency-receipt.json').read_text())}
    for name, version in pins.items():
        assert manifest['dependencies'][name] == '=' + version
        assert locked[name]['version'] == version and locked[name]['source'] == 'registry+https://github.com/rust-lang/crates.io-index'
        assert len(locked[name]['checksum']) == 64
        assert receipts[name] == locked[name], name
    print('PASS: captured TypeScript/Go/core served-byte hashes, exact parser/grammar/serializer pins and registry checksum receipts')


if __name__ == '__main__':
    main()
