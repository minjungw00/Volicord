"""Record an explicitly run supplemental check in a disposable delivery Runtime Home."""

import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


def stdout_assertion(detail, expected_line):
    """Return exact coordinates only for an unambiguous successful observation."""
    if (
        not expected_line or expected_line.splitlines() != [expected_line]
        or detail.get('exit_code') != 0 or detail.get('termination') != 'exited'
        or detail.get('timeout_detected') is not False
        or detail.get('cancellation_requested') is not False
        or detail.get('check_capture', {}).get('target_unchanged_during_run') is not True
    ):
        return None
    stream = detail.get('stdout', {})
    body = stream.get('body')
    if (
        not isinstance(body, str)
        or stream.get('capture_completeness') != 'complete'
        or stream.get('representation') != 'whole_stream'
    ):
        return None
    lines = body.splitlines(keepends=True)
    matches = [index for index, line in enumerate(lines) if line.rstrip('\r\n') == expected_line]
    if len(matches) != 1:
        return None
    index = matches[0]
    if not lines[index].endswith('\n'):
        return None  # A bounded stream can stop halfway through an apparent marker.
    start = len(''.join(lines[:index]).encode())
    proof = expected_line.encode()
    return {'stream': 'stdout', 'start_byte': start, 'end_byte': start + len(proof),
            'sha256': hashlib.sha256(proof).hexdigest()}


def record_delivery_check(*, binary, runtime, original_runtime, repository, project, work,
                          analysis, declaration, command, expected_line, timeout=480):
    """Add a single observed assertion without changing a measured campaign Runtime Home."""
    runtime, original_runtime = Path(runtime).resolve(strict=True), Path(original_runtime).resolve(strict=True)
    if runtime == original_runtime or runtime.is_relative_to(original_runtime):
        raise ValueError('supplemental verification requires a separate delivery Runtime Home')
    base = [binary, '--runtime', runtime, '--repository', repository, '--project', project, '--json']

    def call(*args, deadline=180):
        return json.loads(subprocess.run([*base, *args], cwd=repository, capture_output=True,
                                         check=True, timeout=deadline).stdout)

    with tempfile.TemporaryDirectory(prefix='volicord-delivery-check-') as scratch:
        declaration_path = Path(scratch) / 'declaration.json'
        declaration_path.write_text(json.dumps(declaration))
        captured = call('work', 'source', 'run', '--work', work, '--analysis', analysis,
                        '--retain-seconds', '86400', '--label', declaration['purpose'],
                        '--timeout-seconds', str(timeout), '--check-input', declaration_path,
                        '--', *command, deadline=timeout + 45)
        source = captured['source_id']
        original = call('work', 'source', 'read', '--work', work, '--source', source)
        detail = original['observation']['detail']
        assertion = stdout_assertion(detail, expected_line)
        if assertion is None:
            return {'status': 'unverified', 'project_id': project, 'work_item_id': work,
                    'source_id': source, 'exit_code': detail.get('exit_code')}
        request = Path(scratch) / 'report.json'
        request.write_text(json.dumps({'work_item_id': work, 'source_id': source,
            'assertion_state': 'passed', 'assertion_evidence': assertion, 'retest': None,
            'outcome': declaration['assertion'],
            'next_step': 'Read this scoped check together with the earlier recorded verification.'}))
        result = call('work', 'check', '--input', request)
        if result.get('project_id') != project:
            raise ValueError('supplemental check receipt Project mismatch')
        return {'status': 'recorded', 'project_id': project, 'work_item_id': work,
                'source_id': source, 'receipt': result['receipt']}
