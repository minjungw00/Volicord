#!/usr/bin/env python3
"""Disposable contamination controls through the maintained gate and installer.

Synthetic support stops before Final; this never runs the real aggregate/providers.
"""
from __future__ import annotations
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from unittest.mock import patch

import gate_entrypoint_self_test as entry

ROOT = entry.ROOT


def run_checked(argv, cwd, env):
    result = entry.run(tuple(map(str, argv)), cwd=cwd, env=env)
    assert result.returncode == 0, (result.args, result.returncode, result.stdout, result.stderr)
    return result


def controls(parent):
    invocation_start = len(entry.ENTRYPOINT_INVOCATIONS)
    candidate, env, final_marker, v11_marker = entry.make_candidate(parent)
    shutil.copy2(ROOT / 'rebuild/install.sh', candidate / 'rebuild/install.sh')
    (parent / 'bin/cargo').unlink()  # These controls use the real installed toolchain.
    workspace = candidate / 'rebuild'
    (workspace / 'Cargo.toml').write_text('[workspace]\nmembers=["crates/control"]\nexclude=["crates/dependency","crates/volicord-viewer"]\nresolver="2"\n')
    (workspace / 'Cargo.lock').unlink()
    crate = workspace / 'crates/control'
    (crate / 'src').mkdir(parents=True)
    (crate / 'Cargo.toml').write_text('''[package]
name="build-control"
version="0.1.0"
edition="2021"
[dependencies]
control-dependency={path="../dependency"}
[[bin]]
name="volicord"
path="src/main.rs"
[[bin]]
name="volicord-mcp"
path="src/mcp.rs"
[[bin]]
name="volicord-viewer"
path="src/viewer.rs"
''')
    # The production installer verifies its pinned layout distribution even in
    # this synthetic compiler/output-isolation candidate. Copy those real inputs;
    # resolve the actual package family, without bypassing installer validation.
    layout_source = ROOT / 'rebuild/crates/volicord-viewer'
    layout = workspace / 'crates/volicord-viewer'
    shutil.copytree(layout_source / 'vendor', layout / 'vendor')
    for name in ('Cargo.toml', 'src/diagram_engine.rs', 'src/diagram.rs'):
        target = layout / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(layout_source / name, target)
    version = json.loads((layout / 'vendor/runtime/provenance.json').read_text())['rquickjs']
    manifest = crate / 'Cargo.toml'
    family = ''.join(f'{name}="={version}"\n' for name in ('rquickjs', 'rquickjs-core', 'rquickjs-sys'))
    manifest.write_text(manifest.read_text().replace('[dependencies]\n', '[dependencies]\n' + family))
    dependency = workspace/'crates/dependency'
    (dependency/'src').mkdir(parents=True)
    (dependency/'Cargo.toml').write_text('[package]\nname="control-dependency"\nversion="0.1.0"\nedition="2021"\n[workspace]\n')
    (dependency/'src/lib.rs').write_text('pub fn number() -> u8 { 7 }\n')
    (dependency/'build.rs').write_text('use std::{env, process::Command};\nfn main() -> Result<(), Box<dyn std::error::Error>> {\nlet rustc = env::var("RUSTC")?;\nlet mut command = if let Ok(wrapper) = env::var("RUSTC_WRAPPER") { let mut c = Command::new(wrapper); c.arg(&rustc); c } else { Command::new(&rustc) };\nif !command.arg("--version").status()?.success() { return Err("compiler probe failed".into()); }\nOk(())\n}\n')
    (crate/'tests').mkdir()
    (crate/'tests/identity.rs').write_text('#[test]\nfn integration_target() { assert!(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).is_absolute()); }\n')
    foreign = parent/'foreign'
    (foreign/'src').mkdir(parents=True)
    (foreign/'Cargo.toml').write_text('[package]\nname="foreign-diagnostic"\nversion="0.1.0"\nedition="2021"\n[workspace]\n')
    (foreign/'src/main.rs').write_text('fn main() { println!("diagnostic control"); }\n')
    source = crate / 'src/main.rs'
    source.write_text('fn main() { println!("normal build control"); }\n#[test]\nfn normal() { assert_eq!(2 + 3, 5); }\n')
    (crate/'src/mcp.rs').write_text(source.read_text())
    (crate/'src/viewer.rs').write_text(source.read_text())
    run_checked(['cargo', 'generate-lockfile', '--offline', '--manifest-path', workspace/'Cargo.toml'], candidate, env)
    prefix = parent / 'installed'
    support = candidate / 'rebuild/scripts/check-fixture-manifest'
    entry.write_executable(support, '#!/usr/bin/env python3\nimport subprocess, os, json\nfrom pathlib import Path\n'
        + f'subprocess.run([{str(candidate / "rebuild/install.sh")!r}, "--prefix", {str(prefix)!r}, "--runtime-dir", {str(parent/"runtime")!r}], check=True)\n'
        + 'subprocess.run(["cargo", "test", "--manifest-path", "rebuild/Cargo.toml"], check=True)\n'
        + 'subprocess.run(["cargo", "clippy", "--manifest-path", "rebuild/Cargo.toml", "--all-targets", "--", "-D", "warnings"], check=True)\n'
        + 'subprocess.run(["cargo", "fmt", "--manifest-path", "rebuild/Cargo.toml", "--all", "--", "--check"], check=True)\n'
        + f'out = Path({str(parent)!r})\n'
        + 'rows = []\n'
        + f'cases = [("late-flags", ["cargo", "build", "--manifest-path", "rebuild/Cargo.toml"], {{**os.environ, "RUSTFLAGS": "--cfg diagnostic_control"}}), ("foreign-source", ["cargo", "build", "--manifest-path", {str(foreign/"Cargo.toml")!r}], os.environ)]\n'
        + 'poison = Path(os.environ["CARGO_TARGET_DIR"])/"debug/uncompiled-executable"\n'
        + f'poison.write_text("#!/bin/sh\\ntouch {str(parent/"uncompiled-executed")}\\nexit 99\\n")\n'
        + 'poison.chmod(0o755)\n'
        + 'cases.append(("uncompiled-executable", [os.environ["RUSTC_WRAPPER"], "execute", str(poison)], os.environ))\n'
        + 'for label, argv, env in cases:\n'
        + '    result = subprocess.run(argv, env=env, capture_output=True, text=True)\n'
        + '    (out/(label+".stdout.log")).write_text(result.stdout)\n'
        + '    (out/(label+".stderr.log")).write_text(result.stderr)\n'
        + '    rows.append({"control": label, "argv": argv, "exit_code": result.returncode})\n'
        + '    assert result.returncode != 0 and "build boundary refused:" in result.stderr, (label, result.stderr)\n'
        + '(out/"compiler-controls.json").write_text(json.dumps(rows, indent=2)+"\\n")\n')
    run_checked(['cargo', 'fmt', '--manifest-path', workspace/'Cargo.toml', '--all'], candidate, env)
    run_checked(['git', 'add', '.'], candidate, env)
    run_checked(['git', '-c', 'user.name=Build Control', '-c', 'user.email=build@example.invalid',
                 'commit', '-qm', 'build controls'], candidate, env)
    # Establish misleading artifacts independently before invoking the boundary.
    poison = workspace / 'target/release'
    poison.mkdir(parents=True)
    sentinel = parent / 'poison-executed'
    for name in ('volicord', 'volicord-mcp', 'volicord-viewer'):
        entry.write_executable(poison/name, f'#!/bin/sh\ntouch "{sentinel}"\nexit 99\n')
    old = {p.name: p.read_bytes() for p in poison.iterdir()}
    # This ignored diagnostic target must remain untouched throughout all controls.
    (candidate / '.git/info/exclude').write_text('/rebuild/target/\n/rebuild/.cargo/\n')
    import sys
    sys.path.insert(0, str(ROOT / 'rebuild/validation/shared'))
    import build_boundary
    selected = Path(build_boundary.tool('rustc', env)['sysroot']).name
    arguments = ('gate', '--toolchain', selected, '--external-network', 'available', '--authorize-external-transmission',
                 entry.AUTHORIZATION_ASSERTION, '--authorize-provider-source-transmission',
                 entry.PROVIDER_AUTHORIZATION_ASSERTION, '--provider-model', 'synthetic-model')
    outcomes = []

    def refused(label, changes=None):
        result = entry.invoke(candidate, env | (changes or {}), *arguments)
        assert result.returncode == 2 and 'qualification build refused:' in result.stderr, (label, result.stdout, result.stderr)
        assert not prefix.exists() and not sentinel.exists()
        assert not final_marker.exists() and not v11_marker.exists()
        outcomes.append({'control': label, 'exit_code': result.returncode, 'stderr': result.stderr})

    refused('shared diagnostic target', {'CARGO_TARGET_DIR': str(poison.parent)})
    refused('compiler flags', {'RUSTFLAGS': '--cfg diagnostic_control'})
    refused('ambient toolchain even with explicit selection', {'RUSTUP_TOOLCHAIN': selected})
    shadow = parent/'shadow-bin'
    entry.write_executable(shadow/'cargo-fmt', '#!/bin/sh\nexit 0\n')
    refused('shadowed formatting dispatcher', {'PATH': str(shadow) + ':' + env['PATH']})
    refused('encoded flags', {'CARGO_ENCODED_RUSTFLAGS': '--cfg\x1fdiagnostic_control'})
    refused('compiler cache wrapper', {'RUSTC_WRAPPER': '/unavailable/diagnostic-wrapper'})
    refused('workspace wrapper', {'RUSTC_WORKSPACE_WRAPPER': '/unavailable/diagnostic-wrapper'})
    refused('target runner', {'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER': '/unavailable/diagnostic-runner'})
    refused('new build-dir setting', {'CARGO_BUILD_BUILD_DIR': str(poison.parent)})
    configs = workspace / '.cargo'
    configs.mkdir()
    config = configs/'config.toml'
    config.write_text('[build]\ntarget-dir="../target"\nrustflags=["--cfg", "diagnostic_control"]\n')
    refused('ignored Cargo configuration')
    config.unlink()
    cache_home = parent/'diagnostic-cargo-home'
    cache_home.mkdir()
    (cache_home/'config.toml').write_text('[build]\nrustc-wrapper="/unavailable/diagnostic-wrapper"\n')
    refused('shared Cargo home configuration', {'CARGO_HOME': str(cache_home)})
    original = source.read_text()
    source.write_text(original + '// isolated diagnostic input\n')
    run_checked(['git', 'update-index', '--assume-unchanged', str(source.relative_to(candidate))], candidate, env)
    refused('hidden instrumented source')
    source.write_text(original)
    run_checked(['git', 'update-index', '--no-assume-unchanged', str(source.relative_to(candidate))], candidate, env)
    original_mode = source.stat().st_mode & 0o777
    source.unlink()
    os.mkfifo(source)
    try:
        result = subprocess.run([sys.executable, '-B', '-c',
            'import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); '
            'from build_boundary import inputs; inputs(Path.cwd())',
            str(ROOT / 'rebuild/validation/shared')], cwd=candidate, env=env, capture_output=True,
            text=True, timeout=5, check=False)
        assert result.returncode == 1 and 'unsupported build input type' in result.stderr, result
    finally:
        source.unlink()
        source.write_text(original)
        source.chmod(original_mode)
    source.chmod(original_mode ^ 0o100)
    try:
        refused('changed tracked executable mode')
    finally:
        source.chmod(original_mode)
    ignored_source = crate/'src/hidden.rs'
    (candidate/'.git/info/exclude').open('a').write('/rebuild/crates/control/src/hidden.rs\n')
    ignored_source.write_text('diagnostic source\n')
    refused('ignored compiler input')
    ignored_source.unlink()

    for label, options in (
        ('path selection', ('--toolchain', '/unapproved/compiler')),
        ('missing selection', ('--toolchain',)),
        ('duplicate selection', ('--toolchain', selected, '--toolchain', selected)),
        ('uninstalled selection', ('--toolchain', 'volicord-uninstalled-toolchain-control')),
    ):
        rejected = entry.invoke(candidate, env, 'gate', *options)
        assert rejected.returncode == 2 and 'qualification build refused:' in rejected.stderr, (label, rejected.stderr)
        assert not prefix.exists() and not final_marker.exists() and not v11_marker.exists()
        outcomes.append({'control': label, 'exit_code': rejected.returncode})

    # Invoke the actual gate; its ordinary support calls run the actual installer
    # and Cargo test in the gate-owned target. An intentional support exit 37
    # prevents all real aggregate/external stages.
    result = entry.invoke(candidate, env | {'DOGFOOD_ASSERTIONS_FAIL': '1'}, *arguments)
    assert result.returncode == 1, (result.stdout, result.stderr)
    capsule = entry.structured_stdout(result)
    assert capsule['final_aggregate']['status'] == 'not_run'
    path = Path(next(line.removeprefix('evidence capsule: ') for line in result.stderr.splitlines()
                     if line.startswith('evidence capsule: '))).parent
    admission = json.loads((path/'admission.json').read_text())
    fixture = next(c for c in admission['checks'] if c['name'] == 'fixture_manifest_integrity')
    assert fixture['status'] == 'passed', fixture
    context = json.loads((path/'build/context.json').read_text())
    assert context['initial_target_empty'] is True
    assert context['selected_toolchain'] == {'requested': selected, 'canonical': selected}
    assert context['owned_environment']['RUSTUP_TOOLCHAIN'] == selected
    compiler = context['tools']['rustc']
    assert {'cargo', 'rustc', 'rustdoc', 'clippy-driver', 'cargo-clippy', 'cargo-fmt', 'rustfmt'} <= compiler['toolchain_binaries'].keys()
    assert compiler['compiler_libraries']
    portable = admission['gate_configuration']['toolchain']
    assert portable == build_boundary.portable_toolchain(context)
    assert admission['gate_configuration']['argv'][-2:] == ['--toolchain', selected]
    assert str(Path.home()) not in json.dumps(portable) and str(path) not in json.dumps(portable)
    assert capsule['gate_configuration']['toolchain'] == portable
    # A same-repository nested gate must retain the owned compiler after removing
    # the parent's target/wrapper. Independent fixtures can explicitly leave it.
    parent_env = env | context['owned_environment'] | {
        build_boundary.CONTEXT: str(path/'build/context.json'),
        build_boundary.CONTEXT_HASH: build_boundary.digest(path/'build/context.json')}
    nested = build_boundary.prepare(candidate, parent/'nested-owned', parent_env)
    nested_context = build_boundary.read_context(nested)
    assert nested_context['selected_toolchain']['canonical'] == selected
    assert nested_context['tools'] == context['tools']
    assert nested['CARGO_TARGET_DIR'] != parent_env['CARGO_TARGET_DIR']
    build_boundary.check(nested)
    with patch.object(build_boundary, 'installed_toolchain', return_value={'requested': 'other', 'canonical': 'other'}):
        try:
            build_boundary.prepare(candidate, parent/'nested-changed', parent_env, toolchain='other')
        except ValueError as error:
            assert 'cannot change the parent toolchain' in str(error)
        else:
            raise AssertionError('nested compiler change was accepted')
    detached = build_boundary.inherited_environment(parent_env)
    assert build_boundary.CONTEXT not in detached and 'RUSTUP_TOOLCHAIN' not in detached
    independent_root, _, _, _ = entry.make_candidate(parent/'independent-fixture')
    assert independent_root != candidate
    independent = build_boundary.prepare(independent_root, parent/'independent-default', parent_env)
    assert build_boundary.read_context(independent)['selected_toolchain'] is None
    assert 'RUSTUP_TOOLCHAIN' not in independent
    records = [json.loads(p.read_text()) for p in (path/'build/receipts').glob('*.json')]
    executions = [r for r in records if r['kind'] == 'execution_started']
    installed = [r for r in records if r['kind'] == 'installed_executables']
    assert executions and installed
    for record in executions:
        assert Path(record['binary']['path']).is_relative_to(path/'build/target')
        assert record['compiler_receipts']
    assert all((prefix/'bin'/name).read_bytes() != content for name, content in old.items())
    assert all((poison/name).read_bytes() == content for name, content in old.items())
    assert not sentinel.exists() and not final_marker.exists() and not v11_marker.exists()
    assert not (parent/'uncompiled-executed').exists()
    # Installer must also honor Cargo's selected artifact outside qualification.
    external_target = parent/'normal-custom-target'
    direct = entry.invoke(candidate, env | {'CARGO_TARGET_DIR': str(external_target)}, 'focused',
                          'custom-target-install', '--', str(candidate/'rebuild/install.sh'),
                          '--prefix', str(parent/'direct-install'), '--runtime-dir', str(parent/'direct-runtime'))
    assert direct.returncode == 0, (direct.stdout, direct.stderr)
    assert (external_target/'release/volicord').read_bytes() == (parent/'direct-install/bin/volicord').read_bytes()
    calls = entry.ENTRYPOINT_INVOCATIONS[invocation_start:]
    summary = {'entrypoint_invocations_by_command': {name: calls.count(name) for name in set(calls)},
               'controls': outcomes, 'isolated_gate_exit': result.returncode,
               'intentional_support_exit': 37, 'gate_directory': str(path),
               'custom_target_install_exit': direct.returncode, 'execution_receipts': len(executions),
               'old_target_preserved': True, 'compiler_controls': json.loads((parent/'compiler-controls.json').read_text()),
               'final_and_provider': 'not_run'}
    (parent/'controls.json').write_text(json.dumps(summary, indent=2)+'\n')
    return summary


def main():
    local = ROOT/'rebuild/.local/validation'
    local.mkdir(parents=True, exist_ok=True)
    parent = Path(tempfile.mkdtemp(prefix='build-isolation-controls-', dir=local))
    summary = controls(parent)
    print(json.dumps(summary, indent=2))
    print(f'build isolation controls passed; artifacts: {parent}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
