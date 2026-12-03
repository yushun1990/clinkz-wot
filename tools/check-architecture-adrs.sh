#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
python3 -I - "$root" <<'CHECK'
import re
import sys
import tomllib
from pathlib import Path

root = Path(sys.argv[1])
adr_dir = root / 'docs/ADRs'
index = (adr_dir / 'core.org').read_text()
with (root / 'docs/spec/authority.toml').open('rb') as manifest:
    decision = root / tomllib.load(manifest)['decision']

paths = sorted(adr_dir.glob('[0-9][0-9][0-9][0-9]-*.org'))
records = {'ADR-' + path.name[:4]: path for path in paths}
assert len(records) == len(paths), 'duplicate ADR number'
assert set(records) == set(re.findall(r'ADR-[0-9]{4}', index)), 'decision index differs'
accepted = set()
successors = {}
for identifier, path in records.items():
    record = path.read_text()
    entry = re.search(
        rf'^- \[\[file:{re.escape(path.name)}\]\[{identifier}: .+?\]\] — '
        r'(Accepted|Superseded)\b(?: by (ADR-[0-9]{4}))?', index, re.M,
    )
    assert entry, f'unindexed decision: {path}'
    statuses = re.findall(r'^#\+status: (.*)$', record, re.M)
    assert statuses == [entry[1]], f'status differs from index: {path}'
    if entry[1] == 'Accepted':
        accepted.add(path)
        continue

    # Older v6 index entries share ADR-0025 as their successor.
    successor_id = entry[2] or 'ADR-0025'
    successor = records.get(successor_id)
    assert successor and successor != path, f'invalid successor {successor_id} for {identifier}'
    link = re.escape(f'[[file:{successor.name}][{successor_id}]]')
    disposition = rf'^(?:Superseded (?:as architecture target )?by\s+{link}|{link}\s+supersedes\b)'
    assert re.search(disposition, record, re.M), f'missing successor link from {identifier} to {successor_id}'
    successors[path] = successor

assert decision in accepted, f'authority decision must be an accepted ADR: {decision}'
current = records['ADR-0025']
visited = set()
while current in successors:
    assert current not in visited, f'cycle in architecture succession at {current.name}'
    visited.add(current)
    current = successors[current]
assert current == decision, f'architecture succession ends at {current.name}, expected {decision.name}'

for path in (root / 'docs/design.md', root / 'ARCHITECTURE_GOVERNANCE.md'):
    target = decision.relative_to(path.parent).as_posix()
    assert f']({target})' in path.read_text(), f'missing link to authority decision: {path}'
assert '`MOD-DEPS-001`:' in (root / 'docs/architecture/20-module-boundaries.md').read_text()
print('architecture ADR check: current and superseded decision scopes valid')
CHECK
