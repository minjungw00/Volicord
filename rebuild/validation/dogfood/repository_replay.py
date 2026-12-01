"""Export a private reconstruction package using an exact untracked-file allowlist."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile
import zipfile

from publication import publish_file
import repository_state


UNTRACKED_MODES = {"file": 0o644, "executable": 0o755}


def reconstructed_files(repository, state, patches):
    """Apply both patches to a disposable index and hash its reconstructed blobs."""
    object_format = repository_state.git(repository, 'rev-parse', '--show-object-format').decode().strip()
    objects = repository_state.git_absolute_path(
        repository, 'rev-parse', '--path-format=absolute', '--git-path', 'objects')
    env = {key: value for key, value in os.environ.items() if not key.startswith('GIT_')}
    env.update(GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull, GIT_NO_REPLACE_OBJECTS='1')

    with tempfile.TemporaryDirectory(prefix='volicord-replay-') as directory:
        scratch = Path(directory)

        def git(*args, data=None):
            result = subprocess.run(['git', *args], cwd=scratch, env=env, input=data,
                stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
            if result.returncode:
                raise ValueError('recorded patches do not attest the repository: ' + result.stderr.decode(errors='replace'))
            return result.stdout

        git('init', '--quiet', '--bare', '--template=', f'--object-format={object_format}')
        (scratch / 'objects/source-objects').symlink_to(objects, target_is_directory=True)
        (scratch / 'objects/info/alternates').write_text('source-objects\n')
        git('read-tree', state['final_head'])
        for name in ('staged', 'unstaged'):
            if patches[name]:
                git('apply', '--cached', '--whitespace=nowarn', '-', data=patches[name])
            index = repository_state.read_index(git(*repository_state.INDEX_ARGS))
            if name == 'staged' and index != {item['path']: item for item in state['index']}:
                raise ValueError('recorded patches do not attest the captured staging index')

        untracked = {item['path'] for item in state['untracked']}
        expected = {item['path']: item for item in state['tracked']
                    if item['state'] != 'deleted' and item['path'] not in untracked}
        if set(index) != set(expected):
            raise ValueError('recorded patches do not attest the tracked file inventory')
        identities = blob_identities(scratch, env, {item['object_id'] for item in index.values()})
        for path, entry in index.items():
            key = entry['object_id']
            if expected[path] != {'path': path, 'state': repository_state.FILE_KINDS[entry['mode']],
                                  **identities[key]}:
                raise ValueError(f'recorded patches do not attest tracked file bytes and mode: {path}')


def blob_identities(scratch, env, object_ids):
    result = {}
    with tempfile.TemporaryFile() as requests:
        ordered = sorted(object_ids)
        requests.writelines((object_id + '\n').encode() for object_id in ordered)
        requests.seek(0)
        with subprocess.Popen(['git', 'cat-file', '--batch'], cwd=scratch, env=env,
                stdin=requests, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as process:
            try:
                for object_id in ordered:
                    header = process.stdout.readline(256).split()
                    if header[:2] != [object_id.encode(), b'blob'] or len(header) != 3:
                        raise ValueError('cannot verify a reconstructed Git blob')
                    size = remaining = int(header[2])
                    digest = sha256()
                    while remaining:
                        data = process.stdout.read(min(remaining, 1 << 20))
                        if not data:
                            raise ValueError('reconstructed Git blob was truncated')
                        digest.update(data)
                        remaining -= len(data)
                    if process.stdout.read(1) != b'\n':
                        raise ValueError('incomplete reconstructed Git blob')
                    result[object_id] = {'bytes': size, 'sha256': digest.hexdigest()}
            except BaseException:
                process.kill()
                raise
            if process.wait() != 0:
                raise ValueError('cannot verify reconstructed Git blobs')
    return result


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
    for name in included:
        if files[name]['state'] not in UNTRACKED_MODES:
            raise ValueError(f"unsupported untracked file type for replay: {name!r} ({files[name]['state']})")
        try:
            name.encode('utf-8')
        except UnicodeEncodeError:
            raise ValueError(f'untracked path cannot be represented in the replay ZIP as UTF-8: {name!r}') from None
    reconstructed_files(repository, state, patches)
    evidence = {'repository-state.json': state_bytes,
                **{name + '.patch': patch for name, patch in patches.items()}}
    with publish_file(output) as staged:
        write_verified_archive(staged, evidence, repository, files)
        repository_state.verify(repository, state, publication_stage=staged)
    return {'head': state['final_head'], 'fingerprint': state['fingerprint'], 'untracked': sorted(files)}


def write_untracked_files(archive, repository, files):
    expected = {}
    with repository_state.worktree_directory(repository) as root_fd:
        for name, record in sorted(files.items()):
            mode = stat.S_IFREG | UNTRACKED_MODES[record['state']]
            member = f'untracked/{name}'
            info = zipfile.ZipInfo(member)
            info.create_system = 3
            info.external_attr = mode << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            info.file_size = record['bytes']
            with archive.open(info, 'w') as output:
                observed = repository_state.read_worktree_entry(repository, name, root_fd,
                    output=output, expected_size=record['bytes'])
                if observed != record:
                    raise ValueError(f'untracked file changed: {name!r}')
            expected[member] = (record['bytes'], record['sha256'], mode)
    return expected


def write_verified_archive(path, evidence, repository, files):
    expected = {}
    with zipfile.ZipFile(path, 'x', compression=zipfile.ZIP_DEFLATED) as archive:
        for name, content in evidence.items():
            archive.writestr(name, content)
            expected[name] = (len(content), sha256(content).hexdigest(), None)
        if files:
            expected.update(write_untracked_files(archive, repository, files))
    with zipfile.ZipFile(path) as archive:
        if sorted(archive.namelist()) != sorted(expected):
            raise ValueError('reconstruction ZIP is missing or has unexpected members')
        for info in archive.infolist():
            size, digest, mode = expected[info.filename]
            if info.file_size != size or (mode is not None and info.external_attr >> 16 != mode):
                raise ValueError(f'reconstruction ZIP member metadata changed: {info.filename}')
            with archive.open(info) as saved:
                if file_digest(saved, 'sha256').hexdigest() != digest:
                    raise ValueError(f'reconstruction ZIP member bytes changed: {info.filename}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--attestation', type=Path, required=True)
    parser.add_argument('--repository', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--include-untracked', action='append', default=[], metavar='RELATIVE_PATH')
    args = parser.parse_args()
    try:
        result = export(args.attestation, args.repository, args.output, args.include_untracked)
    except ValueError as error:
        parser.exit(1, f'{parser.prog}: {error}\n')
    print(json.dumps(result))


if __name__ == '__main__':
    main()
