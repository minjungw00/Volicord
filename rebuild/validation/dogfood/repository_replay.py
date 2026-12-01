"""Export a private reconstruction package using an exact untracked-file allowlist."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import stat
import zipfile

import repository_state


def export(attestation, repository, output, included):
    state_bytes = (attestation / 'repository-state.json').read_bytes()
    state = json.loads(state_bytes)
    patches = {name: (attestation / (name + '.patch')).read_bytes() for name in ('staged', 'unstaged')}
    repository_state.verify_retained(state, patches)
    if any(check["outcome"] != "matches" for check in state.get("index_checks", [])):
        raise ValueError("recorded patches do not attest all tracked worktree changes")
    files = {item['path']: item for item in state['untracked']}
    if len(set(included)) != len(included) or set(included) != set(files):
        raise ValueError('complete replay requires explicit inclusion of each attested untracked file')
    repository_state.verify(repository, state)
    extras = {}
    for name in included:
        record = files[name]
        path = repository / name
        # Use the same path safety and file-type rules as the attestation.
        if record['state'] not in {'file', 'executable'} or repository_state.file_state(repository, name) != record:
            raise ValueError(f'untracked file changed: {name}')
        with path.open('rb') as stream:
            content = stream.read(record['bytes'] + 1)
        if len(content) != record['bytes'] or sha256(content).hexdigest() != record['sha256']:
            raise ValueError(f'unsupported or changed untracked file: {name}')
        extras[name] = (content, 0o755 if record['state'] == 'executable' else 0o644)
    repository_state.verify(repository, state)
    with output.open('xb') as stream, zipfile.ZipFile(stream, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
        archive.writestr('repository-state.json', state_bytes)
        for name, patch in patches.items():
            archive.writestr(name + '.patch', patch)
        for name, (content, mode) in sorted(extras.items()):
            info = zipfile.ZipInfo('untracked/' + name)
            info.create_system = 3
            info.external_attr = (stat.S_IFREG | mode) << 16
            archive.writestr(info, content, compress_type=zipfile.ZIP_DEFLATED)
    return {'head': state['final_head'], 'fingerprint': state['fingerprint'], 'untracked': sorted(extras)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--attestation', type=Path, required=True)
    parser.add_argument('--repository', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--include-untracked', action='append', default=[], metavar='RELATIVE_PATH')
    args = parser.parse_args()
    result = export(args.attestation, args.repository, args.output, args.include_untracked)
    print(json.dumps(result))


if __name__ == '__main__':
    main()
