#!/usr/bin/env python3
"""Gate-owned Cargo outputs and local, append-only build/execution receipts.

This is an execution boundary, not a qualification result or a cache cleaner.
"""
from __future__ import annotations

from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import tomllib
import uuid

CONTEXT = "VOLICORD_BUILD_CONTEXT"
CONTEXT_HASH = "VOLICORD_BUILD_CONTEXT_SHA256"
FINAL_TEST_SCOPE = "VOLICORD_FINAL_TEST_SCOPE"
ROOT = Path(__file__).resolve().parents[2]

PRODUCT_BINARIES = ("volicord", "volicord-viewer", "volicord-mcp")

LAYOUT_NOTICES = {
    'elkjs-LICENSE.md': 'elkjs/LICENSE.md',
    'elkjs-provenance.json': 'elkjs/provenance.json',
    'rquickjs-LICENSE': 'runtime/rquickjs-LICENSE',
    'quickjs-LICENSE': 'runtime/quickjs-LICENSE',
    'runtime-provenance.json': 'runtime/provenance.json',
    'NOTICE.md': 'NOTICE.md',
}

READER_FONT_NOTICES = ('OFL.txt', 'provenance.json')
READER_FONT_LICENSE_DIR = Path('share/volicord/licenses/reader-font')


def verified_reader_font(root):
    source = Path(root) / 'crates/volicord-viewer/vendor/reader-font'
    files = json.loads((source / 'provenance.json').read_text())['files']
    if set(files) != {'OFL.txt', 'volicord-korean.woff2'} or any(
            digest(source / name) != expected for name, expected in files.items()):
        raise ValueError('reader font or license differs from pinned provenance')
    return source


def install_reader_font_notices(root, prefix):
    source = verified_reader_font(root)
    destination = Path(prefix) / READER_FONT_LICENSE_DIR
    destination.mkdir(parents=True, exist_ok=True)
    for name in READER_FONT_NOTICES:
        subprocess.run(['install', '-m', '644', str(source / name), str(destination / name)], check=True)
        if digest(source / name) != digest(destination / name):
            raise ValueError('installed reader font notice differs from pinned source')
    return {name: identity(destination / name) for name in READER_FONT_NOTICES}


def uninstall_reader_font_notices(prefix):
    destination = Path(prefix) / READER_FONT_LICENSE_DIR
    for name in READER_FONT_NOTICES:
        (destination / name).unlink(missing_ok=True)
    if destination.is_dir() and not any(destination.iterdir()):
        destination.rmdir()


def layout_dependency_metadata(root):
    """Verify exact local bytes before packaging; never download at installation."""
    viewer = Path(root) / 'crates/volicord-viewer'
    vendor = viewer / 'vendor'
    elk = json.loads((vendor / 'elkjs/provenance.json').read_text())
    runtime = json.loads((vendor / 'runtime/provenance.json').read_text())
    for directory, manifest in ((vendor / 'elkjs', elk), (vendor / 'runtime', runtime)):
        for name, expected in manifest['files'].items():
            if Path(name).name != name or digest(directory / name) != expected:
                raise ValueError('layout dependency bytes differ from pinned provenance')
    dependency = tomllib.loads((viewer / 'Cargo.toml').read_text())['dependencies']['rquickjs']
    if dependency != '=' + runtime['rquickjs']:
        raise ValueError('layout runtime dependency must match its exact license provenance')
    packages = tomllib.loads((Path(root) / 'Cargo.lock').read_text())['package']
    resolved = {p['name']: p for p in packages if p['name'] in ('rquickjs', 'rquickjs-core', 'rquickjs-sys')}
    if set(resolved) != {'rquickjs', 'rquickjs-core', 'rquickjs-sys'} or any(p['version'] != runtime['rquickjs'] for p in resolved.values()):
        raise ValueError('layout runtime lock differs from pinned package family')
    engine = re.search(r'const ENGINE_ID: &str\s*=\s*"([^"]+)"', (viewer / 'src/diagram_engine.rs').read_text())
    renderer = re.search(r'const RENDERER_ID: &str\s*=\s*"([^"]+)"', (viewer / 'src/diagram.rs').read_text())
    if not engine or not renderer or not engine[1].startswith(f"elkjs/{elk['version']};quickjs-ng/rquickjs-{runtime['rquickjs']};"):
        raise ValueError('layout executable identity differs from pinned dependencies')
    return {'format_kind': 'volicord_layout_dependencies', 'format_version': 1,
            'engine': engine[1], 'renderer': renderer[1],
            'elkjs_sha256': elk['files']['elk.bundled.js'],
            'runtime_packages': {name: {'version': p['version'], 'checksum': p['checksum']} for name, p in resolved.items()},
            'notices': {name: digest(vendor / source) for name, source in LAYOUT_NOTICES.items()}}


def install_layout_notices(root, prefix, viewer_identity):
    metadata = layout_dependency_metadata(root)
    destination = Path(prefix) / 'share/volicord/licenses/diagram-layout'
    destination.mkdir(parents=True, exist_ok=True)
    vendor = Path(root) / 'crates/volicord-viewer/vendor'
    for name, source in LAYOUT_NOTICES.items():
        subprocess.run(['install', '-m', '644', str(vendor / source), str(destination / name)], check=True)
        if digest(destination / name) != metadata['notices'][name]:
            raise ValueError('installed layout notice differs from pinned source')
    metadata['viewer'] = viewer_identity
    write(destination / 'manifest.json', metadata)
    return {name: identity(destination / name) for name in (*LAYOUT_NOTICES, 'manifest.json')}


def uninstall_layout_notices(prefix):
    destination = Path(prefix) / 'share/volicord/licenses/diagram-layout'
    for name in (*LAYOUT_NOTICES, 'manifest.json'):
        (destination / name).unlink(missing_ok=True)
    if destination.is_dir() and not any(destination.iterdir()):
        destination.rmdir()


@contextmanager
def open_regular(path):
    def open_file(name, flags):
        return os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK)

    with open(path, 'rb', opener=open_file) as stream:
        mode = os.fstat(stream.fileno()).st_mode
        if not stat.S_ISREG(mode):
            raise ValueError(f'unsupported build input type: {path}')
        yield stream, mode


def digest(path):
    with open_regular(path) as (stream, _):
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def write(path, value):
    Path(path).write_text(json.dumps(value, sort_keys=True, indent=2) + '\n')


def identity(path):
    path = Path(path).resolve(strict=True)
    return {'path': str(path), 'sha256': digest(path)}


def tool(name, env=None):
    env = os.environ if env is None else env
    path = shutil.which(name, path=env.get('PATH'))
    if path is None:
        raise ValueError(f'required build tool unavailable: {name}')
    result = subprocess.run([path, '-vV'], env=env, capture_output=True, text=True, check=True)
    # Rustup proxies share bytes; retain selected compiler/driver bytes as well.
    value = {**identity(path), 'version': result.stdout}
    if name == 'rustc':
        sysroot = Path(subprocess.run([path, '--print', 'sysroot'], env=env, capture_output=True,
                                     text=True, check=True).stdout.strip()).resolve()
        value['sysroot'] = str(sysroot)
        value['toolchain_binaries'] = {name: identity(sysroot / 'bin' / name)
            for name in ('cargo', 'rustc', 'rustdoc', 'clippy-driver', 'cargo-clippy', 'cargo-fmt', 'rustfmt')
            if (sysroot / 'bin' / name).is_file()}
        value['compiler_libraries'] = {p.name: identity(p) for p in sorted((sysroot / 'lib').iterdir())
            if p.is_file() and p.name.startswith(('libLLVM', 'librustc_driver'))}
        if env.get('RUSTUP_TOOLCHAIN'):
            paths, invoked = {}, {}
            for name in value['toolchain_binaries']:
                dispatcher = shutil.which(name, path=env.get('PATH'))
                if dispatcher is None:
                    raise ValueError(f'required toolchain dispatcher unavailable: {name}')
                invoked[name] = str(Path(dispatcher).absolute())
                paths[name] = Path(dispatcher).resolve(strict=True)
            identities = {path: identity(path) for path in set(paths.values())}
            value['dispatchers'] = {name: {**identities[path], 'invoked_path': invoked[name]}
                                    for name, path in paths.items()}
    return value


def installed_toolchain(name, env):
    """Resolve an explicit installed Rustup toolchain, without installing one."""
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]{0,127}', name):
        raise ValueError('toolchain must be an installed Rustup name, not a path or option')
    rustup = shutil.which('rustup', path=env.get('PATH'))
    if rustup is None:
        raise ValueError('explicit toolchain selection requires Rustup')
    command = [rustup, 'which', '--toolchain', name, 'rustc']
    compiler = Path(subprocess.run(command, env={**env, 'RUSTUP_AUTO_INSTALL': '0'},
        capture_output=True, text=True, check=True).stdout.strip()).resolve(strict=True)
    sysroot = compiler.parent.parent
    home = Path(env.get('RUSTUP_HOME', str(Path.home() / '.rustup'))).resolve()
    if compiler != sysroot / 'bin/rustc' or sysroot.parent != home / 'toolchains':
        raise ValueError('selected compiler is outside the installed Rustup toolchains')
    required = ('cargo', 'rustc', 'rustdoc', 'clippy-driver', 'cargo-clippy', 'cargo-fmt', 'rustfmt')
    if any(not (sysroot / 'bin' / tool).is_file() for tool in required):
        raise ValueError('selected toolchain requires installed Cargo, rustdoc, Clippy and rustfmt')
    return {'requested': name, 'canonical': sysroot.name}


def check_dispatchers(selected, env):
    proxy = identity(shutil.which('rustup', path=env.get('PATH')))
    for name, dispatcher in selected['dispatchers'].items():
        if dispatcher['sha256'] not in (proxy['sha256'], selected['toolchain_binaries'][name]['sha256']):
            raise ValueError(f'PATH shadows the selected toolchain dispatcher: {name}')


def portable_toolchain(value):
    """Expose bounded names and hashes; private installation paths stay local."""
    selected = value['tools']['rustc']
    name = Path(selected['sysroot']).name
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._-]{0,127}', name):
        raise ValueError('selected toolchain name is not portable')
    return {'canonical': name, 'selection': value.get('selected_toolchain'),
            'binaries': {name: item['sha256'] for name, item in selected['toolchain_binaries'].items()},
            'dispatchers': {name: item['sha256'] for name, item in selected.get('dispatchers', {}).items()},
            'compiler_libraries': {name: item['sha256'] for name, item in selected['compiler_libraries'].items()}}


def configurations(root, env):
    paths = set()
    for base in (root, *root.parents):
        paths.update((base / '.cargo/config', base / '.cargo/config.toml'))
        paths.update((base / 'rust-toolchain', base / 'rust-toolchain.toml'))
    cargo_home = Path(env.get('CARGO_HOME', str(Path.home() / '.cargo')))
    paths.update((cargo_home / 'config', cargo_home / 'config.toml'))
    return [identity(p) for p in sorted(paths) if p.exists()]


def inputs(root):
    """Hash actual tracked bytes, including skip-worktree/assume-unchanged files."""
    result = subprocess.run(['git', 'ls-files', '-s', '-z'], cwd=root, capture_output=True, check=True)
    files = {}
    for entry in result.stdout.split(b'\0'):
        if not entry:
            continue
        header, raw_path = entry.split(b'\t', 1)
        mode, expected, stage = header.decode().split()
        name = os.fsdecode(raw_path)
        path = root / name
        if stage != '0' or mode not in ('100644', '100755'):
            raise ValueError(f'unsupported build input: {name}')
        with open_regular(path) as (source, source_mode):
            if bool(source_mode & stat.S_IXUSR) != (mode == '100755'):
                raise ValueError(f'build input executable mode differs from index: {name}')
            content = source.read()
        # Git's SHA-1 object format is part of the current repository identity.
        actual = hashlib.sha1(b'blob ' + str(len(content)).encode() + b'\0' + content).hexdigest()
        if actual != expected:
            raise ValueError(f'build input differs from index: {name}')
        files[name] = hashlib.sha256(content).hexdigest()
    # Ignored Rust/config/build-script inputs are not hidden qualification inputs.
    for path in (root / 'crates').rglob('*'):
        if path.is_file() and path.relative_to(root).as_posix() not in files:
            raise ValueError(f'untracked or ignored crate input: {path.relative_to(root)}')
    return files


def inherited_environment(env):
    env = dict(env)
    if CONTEXT in env:
        value = read_context(env)
        # Nested orchestration fixtures get a new target, never the parent's cache.
        for key, expected in value['owned_environment'].items():
            if env.get(key) != expected:
                raise ValueError(f'changed gate build setting: {key}')
            env.pop(key, None)
        env.pop(CONTEXT, None)
        env.pop(CONTEXT_HASH, None)
    return env


def prepare(root, directory, environment, *, toolchain=None):
    """Called before any maintained gate admission/support/build invocation."""
    root, directory = Path(root).resolve(), Path(directory).resolve()
    parent = read_context(environment) if CONTEXT in environment else None
    env = inherited_environment(environment)
    allowed_cargo = {'CARGO_HOME', 'CARGO_TERM_COLOR', 'CARGO_TERM_PROGRESS_WHEN', 'CARGO_TERM_PROGRESS_WIDTH'}
    rejected = sorted(k for k, v in env.items() if v and (
        (k.startswith('CARGO_') and k not in allowed_cargo)
        or k.startswith(('RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC', 'SCCACHE_', 'CCACHE_'))
        or k in {FINAL_TEST_SCOPE, 'RUSTDOC', 'RUSTUP_TOOLCHAIN', 'LD_PRELOAD', 'LD_LIBRARY_PATH',
                 'CC', 'CXX', 'CFLAGS', 'CXXFLAGS', 'LDFLAGS', 'AR'}))
    if rejected:
        raise ValueError('qualification refuses inherited compiler/cache/output settings: ' + ', '.join(rejected))
    configs = configurations(root, env)
    # No ambient Cargo or toolchain configuration is currently part of this workspace.
    # Refuse rather than silently discard a diagnostic wrapper/flag/target override.
    if configs:
        raise ValueError('qualification refuses ambient Cargo/toolchain configuration: ' + ', '.join(p['path'] for p in configs))
    inherited_selection = (parent.get('selected_toolchain')
                           if parent and parent['root'] == str(root) else None)
    if toolchain is None and inherited_selection:
        toolchain = inherited_selection['canonical']
    selection = installed_toolchain(toolchain, env) if toolchain is not None else None
    if inherited_selection and selection['canonical'] != inherited_selection['canonical']:
        raise ValueError('nested gate cannot change the parent toolchain')
    if selection:
        env['RUSTUP_TOOLCHAIN'] = selection['canonical']
    source = inputs(root)
    cargo, rustc = tool('cargo', env), tool('rustc', env)
    if selection:
        check_dispatchers(rustc, env)
        actual_cargo = subprocess.run([rustc['toolchain_binaries']['cargo']['path'], '-vV'],
            env=env, capture_output=True, text=True, check=True).stdout
        if Path(rustc['sysroot']).name != selection['canonical'] or cargo['version'] != actual_cargo:
            raise ValueError('Cargo/compiler do not select the requested toolchain')
    host = next(line.removeprefix('host: ') for line in rustc['version'].splitlines() if line.startswith('host: '))
    target = directory / 'build/target'
    target.mkdir(parents=True, exist_ok=False)
    receipts = directory / 'build/receipts'
    receipts.mkdir()
    observer = root / 'validation/shared/build_boundary.py'
    # Cargo's runner string is split on whitespace, not interpreted by a shell.
    if any(c.isspace() for c in str(observer)):
        raise ValueError('qualification build observer path must contain no whitespace')
    owned = {'CARGO_HOME': env.get('CARGO_HOME', str(Path.home() / '.cargo')),
             'RUSTUP_HOME': env.get('RUSTUP_HOME', str(Path.home() / '.rustup')),
             'CARGO_TARGET_DIR': str(target), 'RUSTC_WRAPPER': str(observer),
             'CARGO_TARGET_' + host.upper().replace('-', '_') + '_RUNNER': str(observer) + ' execute'}
    if selection:
        owned['RUSTUP_TOOLCHAIN'] = selection['canonical']
    head = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=root, text=True, capture_output=True, check=True).stdout.strip()
    value = {'kind': 'qualification_build_inputs', 'attempt': directory.name, 'root': str(root),
             'candidate_head': head, 'source_sha256': source, 'configuration': configs,
             'tools': {'cargo': cargo, 'rustc': rustc}, 'selected_toolchain': selection,
             'owned_environment': owned,
             'compiler_environment': compiler_environment(env | owned),
             'receipts': str(receipts), 'initial_target_empty': not any(target.iterdir()),
             'cargo_home': env.get('CARGO_HOME', str(Path.home() / '.cargo')),
             'rustup_home': env.get('RUSTUP_HOME', str(Path.home() / '.rustup'))}
    path = directory / 'build/context.json'
    write(path, value)
    return env | owned | {CONTEXT: str(path), CONTEXT_HASH: digest(path)}


def read_context(env=None):
    env = os.environ if env is None else env
    path = Path(env[CONTEXT])
    with open_regular(path) as (stream, _):
        body = stream.read()
    if hashlib.sha256(body).hexdigest() != env.get(CONTEXT_HASH):
        raise ValueError('gate build context bytes changed')
    return json.loads(body)


def compiler_environment(env):
    return {k: v for k, v in env.items() if
            k.startswith(('CARGO_BUILD_', 'CARGO_TARGET_', 'CARGO_PROFILE_', 'CARGO_ENCODED_',
                          'RUSTC', 'RUSTFLAGS', 'RUSTDOC', 'SCCACHE_', 'CCACHE_'))
            or k in {'CARGO_HOME', 'CARGO_INCREMENTAL', 'RUSTUP_HOME', 'RUSTUP_TOOLCHAIN',
                     'LD_PRELOAD', 'LD_LIBRARY_PATH', 'CC', 'CXX', 'CFLAGS', 'CXXFLAGS', 'LDFLAGS', 'AR'}}


def check_source_inputs(value, env):
    root = Path(value['root'])
    if configurations(root, env) != value['configuration'] or inputs(root) != value['source_sha256']:
        raise ValueError('gate build source/configuration changed')


def check_bound_source_inputs(root, candidate_head, attempt, env=None):
    env = os.environ if env is None else env
    context = read_context(env)
    if (context['kind'] != 'qualification_build_inputs' or context['root'] != str(root.resolve())
            or context['candidate_head'] != candidate_head or context['attempt'] != attempt):
        raise ValueError('build inputs do not belong to this gate and exact candidate')
    check_source_inputs(context, env)


def check(env=None):
    env = os.environ if env is None else env
    value = read_context(env)
    for key, expected in value['owned_environment'].items():
        if env.get(key) != expected:
            raise ValueError(f'changed gate build setting: {key}')
    if compiler_environment(env) != value['compiler_environment']:
        raise ValueError('gate compiler environment changed')
    check_source_inputs(value, env)
    for name, expected in value['tools'].items():
        if tool(name, env) != expected:
            raise ValueError(f'gate build tool changed: {name}')
    return value


def receipt(value, record):
    path = Path(value['receipts']) / (str(time.time_ns()) + '-' + uuid.uuid4().hex + '.json')
    pending = path.with_suffix('.pending')
    write(pending, {'attempt': value['attempt'], 'context_sha256': os.environ[CONTEXT_HASH], **record})
    pending.replace(path)


def observe_compiler(argv):
    value = read_context()
    # A compiler cache wrapper is not chained. Cargo supplies the selected compiler.
    compiler = identity(argv[0])
    observed = compiler_environment(os.environ)
    expected = dict(value['compiler_environment'])
    selected = value['tools']['rustc']
    if os.environ.get('RUSTUP_TOOLCHAIN') == Path(selected['sysroot']).name:
        expected['RUSTUP_TOOLCHAIN'] = os.environ['RUSTUP_TOOLCHAIN']
    driver = selected['toolchain_binaries'].get('clippy-driver')
    if driver and observed.get('RUSTC_WORKSPACE_WRAPPER') == driver['path']:
        # Cargo carries this setting into dependencies that it invokes directly
        # through rustc; only workspace crates have the driver prepended.
        if compiler == driver:
            if len(argv) < 2 or identity(argv[1]) != selected['toolchain_binaries']['rustc']:
                raise ValueError('Clippy invocation differs from the recorded toolchain')
        elif compiler != selected['toolchain_binaries']['rustc']:
            raise ValueError('dependency compiler differs from the recorded toolchain')
        expected['RUSTC_WORKSPACE_WRAPPER'] = driver['path']
    elif compiler != selected['toolchain_binaries']['rustc']:
        raise ValueError('compiler invocation differs from the recorded toolchain')
    for variable, name in (('RUSTC', 'rustc'), ('RUSTDOC', 'rustdoc')):
        selected_tool = selected['toolchain_binaries'].get(name)
        if selected_tool and observed.get(variable) == selected_tool['path']:
            expected[variable] = selected_tool['path']
    temporary = str(Path(value['owned_environment']['CARGO_TARGET_DIR']) / 'tmp')
    if observed.get('CARGO_TARGET_TMPDIR') == temporary:
        expected['CARGO_TARGET_TMPDIR'] = temporary
    # Cargo adds its toolchain loader search path and an empty encoded-flags
    # variable. Neither may hide nonempty caller-supplied compilation settings.
    normalize = lambda env: {k: v for k, v in env.items() if v and k != 'LD_LIBRARY_PATH'}
    if normalize(observed) != normalize(expected):
        changed = sorted(k for k in normalize(observed).keys() | normalize(expected).keys()
                         if normalize(observed).get(k) != normalize(expected).get(k))
        raise ValueError('compiler invocation changed the gate environment: ' + ', '.join(changed))
    root = Path(value['root'])
    if inputs(root) != value['source_sha256'] or configurations(root, os.environ) != value['configuration']:
        raise ValueError('compiler invocation changed gate source/configuration')
    registry = Path(value['cargo_home']).resolve() / 'registry/src'
    for arg in argv[1:]:
        if arg.endswith('.rs') and Path(arg).is_file():
            source = Path(arg).resolve()
            relative = source.relative_to(root).as_posix() if source.is_relative_to(root) else None
            if relative not in value['source_sha256'] and not source.is_relative_to(registry):
                raise ValueError('compiler source is outside the recorded candidate and registry')
    out = None
    if '--out-dir' in argv:
        out = Path(argv[argv.index('--out-dir') + 1]).resolve()
        target = Path(value['owned_environment']['CARGO_TARGET_DIR'])
        if not out.is_relative_to(target):
            raise ValueError('compiler output escaped gate target')
    # Preserve Cargo jobserver descriptors, just as a transparent exec wrapper does.
    code = subprocess.call(argv, close_fds=False)
    outputs = []
    if code == 0 and out is not None and '--crate-name' in argv:
        name = argv[argv.index('--crate-name') + 1]
        extra = next((arg.split('=', 1)[1] for arg in argv if arg.startswith('extra-filename=')), '')
        for path in out.glob('*' + name + extra + '*'):
            if path.is_file():
                outputs.append(identity(path))
    receipt(value, {'kind': 'compiler', 'argv': argv, 'cwd': str(Path.cwd()), 'compiler': compiler,
                    'compiler_environment': observed,
                    'exit_code': code, 'outputs': outputs,
                    'inputs': [identity(arg) for arg in argv[1:] if arg.endswith('.rs') and Path(arg).is_file()]})
    return code


def execute(argv):
    value = read_context()
    binary = identity(argv[0])
    matches = [p.name for p in Path(value['receipts']).glob('*.json')
               if any(output == binary for output in json.loads(p.read_text()).get('outputs', []))]
    if not matches:
        raise ValueError('executed binary has no matching gate compiler receipt')
    execution_id = uuid.uuid4().hex
    scope = os.environ.get(FINAL_TEST_SCOPE)
    scope_fields = {'final_test_scope': scope} if scope is not None else {}
    receipt(value, {'kind': 'execution_started', 'execution_id': execution_id,
                    'binary': binary, 'compiler_receipts': matches, 'argv': argv, **scope_fields})
    # Preserve Cargo jobserver descriptors, just as a transparent exec wrapper does.
    if scope is not None:
        code, observations = run_final_test_binary(argv)
        scope_fields.update(observations)
    else:
        code = subprocess.call(argv, close_fds=False)
    receipt(value, {'kind': 'execution_finished', 'execution_id': execution_id,
                    'binary': binary, 'exit_code': code, **scope_fields})
    return code


def run_final_test_binary(argv):
    from gate_evidence import MAX_RESULT_BYTES, bytes_identity, libtest_records
    from process_capture import relay_stdout_until_exit

    env = dict(os.environ)
    del env[FINAL_TEST_SCOPE]
    body = bytearray()
    size = 0

    def forward(chunk):
        nonlocal size
        sys.stdout.buffer.write(chunk)
        sys.stdout.buffer.flush()
        size += len(chunk)
        if size <= MAX_RESULT_BYTES:
            body.extend(chunk)

    with subprocess.Popen(argv, stdout=subprocess.PIPE, env=env, close_fds=False) as child:
        code = relay_stdout_until_exit(child, forward)
    if size > MAX_RESULT_BYTES:
        raise ValueError("Final test binary output exceeds its receipt bound")
    return code, {"test_stdout": bytes_identity(body),
                  "test_results": libtest_records(body.decode("utf-8", errors="replace"))}


def cargo_profile(item):
    """Observed Cargo code-generation settings, never inferred from a path."""
    profile = item.get('profile')
    if (not isinstance(profile, dict)
            or set(profile) != {'opt_level', 'debuginfo', 'debug_assertions', 'overflow_checks', 'test'}
            or profile.get('opt_level') not in ('0', '1', '2', '3', 's', 'z')
            or any(type(profile.get(key)) is not bool
                   for key in ('debug_assertions', 'overflow_checks', 'test'))
            or profile['test']
            or not (profile.get('debuginfo') is None
                    or type(profile.get('debuginfo')) is int and profile['debuginfo'] in (0, 1, 2))):
        raise ValueError('Cargo executable profile is missing or unsupported')
    return profile


def artifact_profile(attempt, name):
    """Inspect a selected build's preserved profile and current executable bytes.

    This is a diagnostic comparison prerequisite, not gate qualification. Missing
    historical metadata stays unknown; familiar debug/release paths supply none.
    """
    attempt = Path(attempt)
    result = json.loads((attempt / 'result.json').read_text())
    command = json.loads((attempt / 'command.json').read_text())
    if result.get('exit_code') != 0 or result.get('selection') != 'admitted':
        raise ValueError('build artifact selection was not admitted')
    artifact = result['artifacts'][name]
    if identity(artifact['path']) != artifact:
        raise ValueError('selected executable changed after its build')
    observed = []
    with (attempt / 'stdout.log').open() as stream:
        for line in stream:
            item = json.loads(line)
            if (item.get('reason') == 'compiler-artifact'
                    and item.get('executable') and item['target']['name'] == name):
                if str(Path(item['executable']).resolve()) != artifact['path']:
                    raise ValueError('Cargo executable path differs from selection')
                observed.append(cargo_profile(item))
    if len(observed) != 1 or result.get('profiles', {}).get(name) != observed[0]:
        raise ValueError('selected executable profile is unknown or inconsistent')
    requested = command.get('requested_profile')
    if requested not in ('dev', 'release'):
        raise ValueError('requested build profile is unknown')
    if ('--release' in command['argv']) != (requested == 'release'):
        raise ValueError('requested build profile disagrees with command')
    compiler = command['rustc']['toolchain_binaries']['rustc']['sha256']
    if not isinstance(compiler, str) or re.fullmatch('[0-9a-f]{64}', compiler) is None:
        raise ValueError('selected compiler identity is unknown')
    return {'executable_sha256': artifact['sha256'], 'requested_profile': requested,
            'cargo_profile': observed[0], 'compiler_sha256': compiler}


def compare_artifact_profiles(left, right, name):
    first, second = artifact_profile(left, name), artifact_profile(right, name)
    for field in ('requested_profile', 'cargo_profile', 'compiler_sha256'):
        if first[field] != second[field]:
            raise ValueError(f'runtime comparison refused: {field} mismatch')
    return {'comparison_scope': 'compiler_and_cargo_profile_only',
            'state': 'matching', 'left': first, 'right': second}


def build_binaries(root, names, *, release=False):
    root = Path(root).resolve()
    local = root / '.local/builds'
    local.mkdir(parents=True, exist_ok=True)
    attempt = Path(tempfile.mkdtemp(prefix='cargo-', dir=local))
    before = check() if CONTEXT in os.environ else None
    command = ['cargo', 'build', '--manifest-path', str(root / 'Cargo.toml'), '--message-format=json']
    if release:
        command.append('--release')
    for name in names:
        command.extend(['--bin', name])
    write(attempt / 'command.json', {'argv': command, 'cwd': str(root),
          'requested_profile': 'release' if release else 'dev',
          'context': os.environ.get(CONTEXT), 'context_sha256': os.environ.get(CONTEXT_HASH),
          'source_sha256': {str(p.relative_to(root)): digest(p) for p in
              [*root.glob('Cargo.*'), *(root/'crates').rglob('*')] if p.is_file()},
          'compiler_environment_sha256': {k: hashlib.sha256(v.encode()).hexdigest() for k, v in os.environ.items()
              if k.startswith(('CARGO_', 'RUST', 'CC', 'CXX', 'LD_', 'AR'))},
          'configuration': configurations(root, os.environ), 'cargo': tool('cargo'), 'rustc': tool('rustc')})
    with (attempt / 'stdout.log').open('wb') as stdout, (attempt / 'stderr.log').open('wb') as stderr:
        result = subprocess.run(command, cwd=root, stdout=stdout, stderr=stderr, check=False)
    artifacts, profiles = {}, {}
    # Preserve process completion even when artifact admission subsequently refuses.
    write(attempt / 'result.json', {'exit_code': result.returncode, 'selection': 'pending' if result.returncode == 0 else 'not_run', 'artifacts': artifacts})
    print(f'Cargo build receipt: {attempt}', file=sys.stderr)
    try:
        if result.returncode == 0:
            for line in (attempt / 'stdout.log').read_text().splitlines():
                item = json.loads(line)
                if item.get('reason') == 'compiler-artifact' and item.get('executable') and item['target']['name'] in names:
                    name = item['target']['name']
                    if name in artifacts:
                        raise ValueError(f'ambiguous executable: {name}')
                    artifacts[name] = identity(item['executable'])
                    profiles[name] = cargo_profile(item)
            if set(artifacts) != set(names):
                raise ValueError('Cargo did not produce the requested executables')
            if before:
                check()
                target = Path(before['owned_environment']['CARGO_TARGET_DIR'])
                if any(not Path(item['path']).is_relative_to(target) for item in artifacts.values()):
                    raise ValueError('Cargo selected an executable outside the gate target')
                for item in artifacts.values():
                    # Selection must bind to compilation, not merely to a familiar path.
                    matches = [p.name for p in Path(before['receipts']).glob('*.json')
                               if any(output['sha256'] == item['sha256'] for output in json.loads(p.read_text()).get('outputs', []))]
                    if not matches:
                        raise ValueError('Cargo artifact lacks a gate compiler receipt')
                receipt(before, {'kind': 'cargo_artifact_selection', 'artifacts': artifacts,
                                 'profiles': profiles, 'build_attempt': str(attempt)})
    except (OSError, ValueError, KeyError) as error:
        write(attempt / 'result.json', {'exit_code': result.returncode,
              'selection': 'refused', 'reason': str(error), 'artifacts': {}})
        raise
    write(attempt / 'result.json', {'exit_code': result.returncode,
          'selection': 'admitted' if result.returncode == 0 else 'not_run',
          'artifacts': artifacts, 'profiles': profiles})
    if result.returncode:
        sys.stderr.write((attempt / 'stderr.log').read_text())
        raise ValueError(f'Cargo build failed: exit={result.returncode}')
    return artifacts


def install_binaries(prefix):
    layout_dependency_metadata(ROOT)
    verified_reader_font(ROOT)
    artifacts = build_binaries(ROOT, PRODUCT_BINARIES, release=True)
    destination = Path(prefix) / 'bin'
    destination.mkdir(parents=True, exist_ok=True)
    for name, artifact in artifacts.items():
        if identity(artifact['path']) != artifact:
            raise ValueError('selected Cargo executable changed before installation')
        subprocess.run(['install', '-m', '755', artifact['path'], str(destination / name)], check=True)
        if digest(destination / name) != artifact['sha256']:
            raise ValueError('installed executable differs from Cargo artifact')
    notices = install_layout_notices(ROOT, prefix, identity(destination / 'volicord-viewer'))
    font_notices = install_reader_font_notices(ROOT, prefix)
    if CONTEXT in os.environ:
        receipt(read_context(), {'kind': 'installed_executables', 'artifacts': artifacts,
                                'installed': {name: identity(destination/name) for name in artifacts},
                                'layout_notices': notices, 'reader_font_notices': font_notices})


def main():
    try:
        if sys.argv[1] == 'compare-profiles':
            if len(sys.argv) != 5:
                raise ValueError('compare-profiles requires name and two build receipt directories')
            print(json.dumps(compare_artifact_profiles(sys.argv[3], sys.argv[4], sys.argv[2])))
            return 0
        if sys.argv[1] == 'install':
            install_binaries(sys.argv[2])
            return 0
        elif sys.argv[1] == 'uninstall-notices':
            uninstall_layout_notices(sys.argv[2])
            uninstall_reader_font_notices(sys.argv[2])
            return 0
        if sys.argv[1] == 'execute':
            return execute(sys.argv[2:])
        return observe_compiler(sys.argv[1:])
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        if CONTEXT in os.environ:
            try:
                receipt(read_context(), {'kind': 'observer_refused', 'argv': sys.argv[1:],
                                         'observer_exit_code': 2, 'reason': str(error)})
            except (OSError, ValueError, KeyError):
                pass
        print(f'build boundary refused: {error}', file=sys.stderr)
        return 2


if __name__ == '__main__':
    raise SystemExit(main())
