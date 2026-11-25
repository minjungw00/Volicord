"""Wait for campaign reader captures, with a diagnostic handoff on interruption."""

import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
import time
import zipfile


def attempts(role):
    return sorted((p for p in role.glob('turn-*') if p.is_dir() and re.fullmatch(r'turn-[1-9][0-9]*', p.name)),
                  key=lambda p: int(p.name.removeprefix('turn-')))


def read_object(path):
    try:
        return json.loads(path.read_bytes())
    except (FileNotFoundError, json.JSONDecodeError):
        # The operator may still be writing the current receipt.
        return None


def inspect_roles(configuration, execution):
    candidate = configuration['candidate_head']
    observations = []
    for slot, work in sorted(configuration['works'].items()):
        if not re.fullmatch(r'[a-z0-9-]+', slot):
            raise ValueError('invalid Work slot in reader execution')
        for role in (('start', 'resume') if len(work['session_slot_ids']) == 2 else ('start',)):
            key = f'{slot}.{role}'
            path = execution / key
            history = attempts(path)
            last = history[-1] if history else None
            result = read_object(last / 'result.json') if last is not None else None
            first = read_object(path / 'first-completed-turn-public-reading/manifest.json')
            row = {'slot': slot, 'role': role, 'execution_key': key,
                   'first_completion_captured': isinstance(first, dict) and first.get('candidate') == candidate,
                   'state': 'awaiting_execution' if not history else 'in_progress'}
            if result is not None:
                if (not isinstance(result, dict) or (result.get('candidate'), result.get('slot'), result.get('role'))
                        != (candidate, slot, role) or type(result.get('exit_code')) is not int
                        or type(result.get('turn_completed')) is not bool):
                    raise ValueError(f'invalid host execution receipt for {key}')
                row.update(attempt=last.name, exit_code=result['exit_code'])
                planned = read_object(last / 'operator-interruption.json')
                if result['exit_code'] != 0 or not result['turn_completed']:
                    if (isinstance(planned, dict) and planned.get('candidate') == candidate
                            and planned.get('signal') in {'SIGINT', 'SIGTERM'}
                            and result.get('mode') == 'interrupt-after-edit'):
                        row['state'] = 'awaiting_controlled_resume'
                    else:
                        code = result.get('failure_code')
                        row.update(state='interrupted', failure_code=(code if isinstance(code, str)
                                   and re.fullmatch(r'[a-z][a-z0-9_]{0,63}', code) else 'host_execution_failed'))
                else:
                    row['state'] = 'ready' if row['first_completion_captured'] else 'awaiting_capture'
            observations.append(row)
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
