"""Fail closed before building or packaging a centrally managed Craft app."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tomllib

FORBIDDEN = re.compile(
    r'\bUpdater\s*::\s*new\s*\(|\bCheckResultDialog\s*::|'
    r'\.check_at_start\s*\(|\.check_now\s*\(|'
    r'\bself_update\s*::\s*(?:finish|prepare|install|start)\s*\(|'
    r'\bcraft\s*::\s*update\b|\bcraft_update\b|\bupdates_ui\s*::|\bstub_update_check\s*\(|'
    r'\bfn\s+(?:start_update_check|check_for_updates|start_pending_update|enable_update_checks|set_startup_update_check|with_updater)\s*\('
)


def verify(repo):
    tracked = subprocess.check_output(['git', '-C', str(repo), 'ls-files', '-z', '*.rs'], text=True)
    violations = []
    # A dormant compatibility shim still leaves an updater in the product. Reject
    # the dependency and API as well as startup/manual calls.
    manifests = [repo / 'Cargo.toml', *repo.glob('apps/*/Cargo.toml'),
                 *repo.glob('crates/*/Cargo.toml')]
    facade = repo / 'vendor/craft-offline/Cargo.toml'
    if facade.exists():
        manifests.append(facade)
    def inspect(value, name):
        if isinstance(value, dict):
            for key, child in value.items():
                if key == 'craft-update':
                    violations.append(f'{name}: forbidden craft-update dependency')
                if key == 'craft' and isinstance(child, dict) and any(
                        feature == 'update' or feature.startswith('update-')
                        for feature in child.get('features', [])):
                    violations.append(f'{name}: forbidden craft updater feature')
                inspect(child, name)
        elif isinstance(value, list):
            for child in value:
                inspect(child, name)
    for path in manifests:
        inspect(tomllib.loads(path.read_text(encoding='utf8')), str(path.relative_to(repo)))
    lock = tomllib.loads((repo / 'Cargo.lock').read_text(encoding='utf8'))
    if any(p['name'] == 'craft-update' for p in lock['package']):
        violations.append('Cargo.lock: craft-update must be absent, including optional dependencies')
    root_manifest = tomllib.loads((repo / 'Cargo.toml').read_text(encoding='utf8'))
    for package, source_file, guard in [
            ('ureq', 'src/agent.rs', 'offline_http_policy()?;'),
            ('webbrowser', 'src/lib.rs', 'offline_browser_policy()?;')]:
        entries = [p for p in lock['package'] if p['name'] == package]
        if not entries:
            continue
        patch = root_manifest.get('patch', {}).get('crates-io', {}).get(package, {})
        directory = repo / 'vendor' / (package + '-offline')
        if (any(p.get('source') for p in entries)
                or patch.get('path') != 'vendor/' + package + '-offline'
                or not (directory / source_file).exists()
                or guard not in (directory / source_file).read_text(encoding='utf8')):
            violations.append(f'{package}: required offline transport patch absent')
    platform_patch = root_manifest.get('patch', {}).get(
        'https://github.com/storytold/craft-libs', {}).get('craft-platform', {})
    platform_open = repo / 'vendor/craft-platform-offline/src/open.rs'
    if (platform_patch.get('path') != 'vendor/craft-platform-offline'
            or not platform_open.exists()
            or 'offline_external_open_policy(target)?;' not in platform_open.read_text(encoding='utf8')):
        violations.append('craft-platform: required offline external-link guard absent')
    checked = 0
    for name in tracked.split('\0'):
        if not name or not name.startswith(('apps/', 'crates/')) or '/tests/' in name or name.endswith(('_tests.rs', '/tests.rs')):
            continue
        path = repo / name
        if not path.exists():
            continue
        source = path.read_text(encoding='utf8')
        for match in FORBIDDEN.finditer(source):
            violations.append(f'{name}:{source[:match.start()].count(chr(10)) + 1}: {match.group()}')
        checked += 1
    if violations:
        raise RuntimeError('In-app updater restored:\n' + '\n'.join(violations))
    return {'updater_absent': True, 'updater_dependency_absent': True,
            'checked_manifests': len(manifests), 'checked_rust_files': checked,
            'revision': subprocess.check_output(['git', '-C', str(repo), 'rev-parse', 'HEAD'], text=True).strip()}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--repo', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    repos = [args.repo] if args.repo else [Path(__file__).resolve().parents[1]]
    results = {repo.name: verify(repo) for repo in repos}
    if args.output:
        args.output.write_text(json.dumps(results, indent=2), encoding='utf8')
    print(json.dumps(results, indent=2))
