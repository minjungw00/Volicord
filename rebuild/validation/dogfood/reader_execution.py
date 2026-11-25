"""Wait for campaign reader captures, with a diagnostic handoff on interruption."""

from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
import time
import zipfile


SUPERVISOR_LEASE = 'supervisor-lease.json'


def expected_roles(configuration):
    for slot, work in sorted(configuration['works'].items()):
        if not re.fullmatch(r'[a-z0-9-]+', slot):
            raise ValueError('invalid Work slot in reader execution')
        for role in (('start', 'resume') if len(work['session_slot_ids']) == 2 else ('start',)):
            yield slot, role


def attempts(role):
    return sorted((p for p in role.glob('turn-*') if p.is_dir() and re.fullmatch(r'turn-[1-9][0-9]*', p.name)),
                  key=lambda p: int(p.name.removeprefix('turn-')))


def read_object(path):
    try:
        return json.loads(path.read_bytes())
    except (FileNotFoundError, json.JSONDecodeError):
        # The operator may still be writing the current receipt.
        return None


@contextmanager
def supervise_attempt(configuration, execution, slot, role, attempt):
    """Hold an attempt lease until its producer has saved the terminal receipt."""
    import fcntl

    if (slot, role) not in expected_roles(configuration) or type(attempt) is not int or attempt < 1:
        raise ValueError('invalid supervised reader attempt')
    name = f'turn-{attempt}'
    directory = execution / f'{slot}.{role}' / name
    directory.mkdir(parents=True, exist_ok=True)
    if (directory / 'result.json').exists():
        raise ValueError('reader attempt already has a terminal receipt')
    binding = {'candidate': configuration['candidate_head'], 'slot': slot, 'role': role, 'attempt': name}
    # Publish the actual locked inode. Pollers never see an unlocked start marker.
    with tempfile.TemporaryDirectory(prefix='.reader-lease-', dir=directory) as scratch:
        path = Path(scratch) / 'lease'
        with path.open('xb') as lease:
            fcntl.flock(lease, fcntl.LOCK_EX | fcntl.LOCK_NB)
            lease.write(json.dumps(binding).encode('utf-8'))
            lease.flush()
            os.link(path, directory / SUPERVISOR_LEASE)
            yield directory


def supervisor_departed(attempt, candidate, slot, role):
    try:
        stream = (attempt / SUPERVISOR_LEASE).open('rb')
    except FileNotFoundError:
        return False
    import fcntl

    with stream:
        binding = json.load(stream)
        if binding != {'candidate': candidate, 'slot': slot, 'role': role, 'attempt': attempt.name}:
            raise ValueError(f'invalid reader supervisor lease for {slot}.{role}')
        try:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return False
    return True


def inspect_attempt(candidate, slot, role, history, first):
    key = f'{slot}.{role}'
    row = {'slot': slot, 'role': role, 'execution_key': key,
           'first_completion_captured': isinstance(first, dict) and first.get('candidate') == candidate,
           'state': 'awaiting_execution' if not history else 'in_progress'}
    if not history:
        return row
    last = history[-1]
    receipt = last / 'result.json'
    result = read_object(receipt)
    if result is None and supervisor_departed(last, candidate, slot, role):
        # The producer can publish the result just before releasing the lock.
        result = read_object(receipt)
        if result is None:
            row.update(state='interrupted', attempt=last.name, failure_code='supervisor_receipt_missing')
    if result is None:
        return row
    if (not isinstance(result, dict) or (result.get('candidate'), result.get('slot'), result.get('role'))
            != (candidate, slot, role) or type(result.get('exit_code')) is not int
            or type(result.get('turn_completed')) is not bool):
        raise ValueError(f'invalid host execution receipt for {key}')
    row.update(attempt=last.name, exit_code=result['exit_code'])
    if result['exit_code'] == 0 and result['turn_completed']:
        row['state'] = 'ready' if row['first_completion_captured'] else 'awaiting_capture'
        return row
    planned = read_object(last / 'operator-interruption.json')
    if (isinstance(planned, dict) and planned.get('candidate') == candidate
            and planned.get('signal') in {'SIGINT', 'SIGTERM'}
            and result.get('mode') == 'interrupt-after-edit'):
        row['state'] = 'awaiting_controlled_resume'
    else:
        code = result.get('failure_code')
        row.update(state='interrupted', failure_code=(code if isinstance(code, str)
                   and re.fullmatch(r'[a-z][a-z0-9_]{0,63}', code) else 'host_execution_failed'))
    return row


def inspect_roles(configuration, execution):
    candidate = configuration['candidate_head']
    observations = []
    for slot, role in expected_roles(configuration):
        path = execution / f'{slot}.{role}'
        first = read_object(path / 'first-completed-turn-public-reading/manifest.json')
        observations.append(inspect_attempt(candidate, slot, role, attempts(path), first))
    if not observations:
        raise ValueError('no expected reader executions')
    return observations


def wait(configuration, execution, timeout_seconds, *, now=time.monotonic, wait_for=time.sleep):
    if type(timeout_seconds) is not int or timeout_seconds <= 0:
        raise ValueError('reader execution wait must have a positive deadline')
    deadline = now() + timeout_seconds
    while True:
        rows = inspect_roles(configuration, execution)
        if any(row['state'] == 'interrupted' for row in rows):
            state = 'interrupted'
        elif all(row['state'] == 'ready' for row in rows):
            state = 'ready'
        elif now() >= deadline:
            state = 'deadline_elapsed'
        else:
            wait_for(min(5, max(0, deadline - now())))
            continue
        return {'kind': 'dogfood_reader_execution_status', 'schema_version': 1,
                'candidate': configuration['candidate_head'], 'state': state, 'executions': rows}


def capture_diagnostic(report, execution: Path, destination: Path):
    """Preserve captured reader bytes separately from a qualified campaign."""
    if report['state'] == 'ready':
        raise ValueError('ready campaigns use the complete collection')
    files = {}
    for row in report['executions']:
        if not row['first_completion_captured']:
            continue
        key = row['execution_key']
        folder = execution / key / 'first-completed-turn-public-reading'
        manifest = (folder / 'manifest.json').read_bytes()
        captured = json.loads(manifest)
        if (captured.get('candidate'), captured.get('slot'), captured.get('role')) != (
                report['candidate'], row['slot'], row['role']):
            raise ValueError(f'first reader capture changed for {key}')
        snapshots = captured.get('viewer_snapshots', ())
        if len(snapshots) != 2 or {s['language'] for s in snapshots} != {'en', 'ko'}:
            raise ValueError(f'expected two first reader captures for {key}')
        for item in snapshots:
            name = f"first-{item['language']}.html"
            if item['file'] != name:
                raise ValueError(f'unexpected first reader filename for {key}')
            data = (folder / name).read_bytes()
            if hashlib.sha256(data).hexdigest() != item['sha256']:
                raise ValueError(f'first reader capture hash changed for {key}')
            files[f'{key}/{name}'] = data
        files[f'{key}/manifest.json'] = manifest
    files['execution-status.json'] = (json.dumps(report, indent=2, sort_keys=True) + '\n').encode()
    inventory = {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}
    with tempfile.TemporaryDirectory(prefix='.reader-diagnostic-', dir=destination.parent) as scratch:
        path = Path(scratch) / 'reader-diagnostic.zip'
        with zipfile.ZipFile(path, 'x', zipfile.ZIP_DEFLATED) as archive:
            for name, data in sorted(files.items()):
                archive.writestr(name, data)
            archive.writestr('file-sha256.json', json.dumps(inventory, sort_keys=True) + '\n')
        with zipfile.ZipFile(path) as archive:
            if archive.testzip() is not None:
                raise ValueError('reader diagnostic archive verification failed')
        os.chmod(path, 0o600)
        os.link(path, destination)
