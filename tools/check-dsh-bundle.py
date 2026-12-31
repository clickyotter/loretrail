#!/usr/bin/env python3
"""Install and boot the DSH bundle in a disposable profile on Linux/macOS.

Uses a synthetic stdio server, not a real LoreTrail binary or database. This
checks the actual DSH host, not model output or platform-specific CLI release
compatibility. The package install may download public npm dependencies.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import tempfile
import time

REPO = Path(__file__).resolve().parents[1]

FIXTURE = r'''#!/usr/bin/env node
const fs = require('node:fs');
const readline = require('node:readline');
const path = require('node:path');
const trace = path.join(__dirname, 'trace.jsonl');
function record(value) { fs.appendFileSync(trace, JSON.stringify(value) + '\n'); }
record({ event: 'spawn', args: process.argv.slice(2) });
readline.createInterface({ input: process.stdin }).on('line', line => {
  const req = JSON.parse(line);
  record({ event: req.method });
  if (req.id === undefined) return;
  let result = {};
  if (req.method === 'initialize') result = { protocolVersion: req.params.protocolVersion,
    capabilities: { tools: {} }, serverInfo: { name: 'loretrail-synthetic', version: '0.0.0' } };
  if (req.method === 'tools/list') result = { tools: [{ name: 'loretrail_status',
    description: 'Synthetic status (not LoreTrail)', inputSchema: { type: 'object', properties: {} } }] };
  console.log(JSON.stringify({ jsonrpc: '2.0', id: req.id, result }));
});
'''


def run(dsh, *args, env, timeout=180):
    return subprocess.run([dsh, *args], env=env, cwd=REPO, timeout=timeout,
                          check=True, text=True, capture_output=True).stdout


def events(trace):
    if not trace.exists():
        return []
    return [json.loads(line) for line in trace.read_text().splitlines()]


def boot(dsh, root, env, profile_patch, config, fixture, enabled):
    trace = fixture.parent / 'trace.jsonl'
    trace.unlink(missing_ok=True)
    profile_patch.write_text('- id: loretrail-knowledge\n  config: ' + json.dumps(config | {'enabled': enabled}) + '\n')
    with (root / 'stdout').open('wb') as out, (root / 'stderr').open('wb') as err:
        proc = subprocess.Popen([dsh, '--profile', 'sdk'], env=env, cwd=root,
                                stdin=subprocess.PIPE, stdout=out, stderr=err,
                                start_new_session=True)
        try:
            deadline = time.monotonic() + (40 if enabled else 15)
            while time.monotonic() < deadline and proc.poll() is None:
                if enabled and any(e['event'] == 'tools/list' for e in events(trace)):
                    break
                time.sleep(0.2)
            assert proc.poll() is None, 'DSH boot exited early: ' + (root / 'stderr').read_text()[-1500:]
            proc.stdin.write(b'{"jsonrpc":"2.0","id":1,"method":"shutdown","params":{}}\n')
            proc.stdin.flush()
            assert proc.wait(timeout=15) == 0, 'DSH shutdown failed'
            responses = [json.loads(line) for line in (root / 'stdout').read_text().splitlines() if line.strip()]
            assert any(r.get('id') == 1 and 'result' in r for r in responses), 'shutdown response missing'
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait()
    observed = events(trace)
    if enabled:
        required = {'initialize', 'notifications/initialized', 'tools/list'}
        assert required <= {e['event'] for e in observed}, 'MCP handshake/tool discovery incomplete'
        spawns = [e['args'] for e in observed if e['event'] == 'spawn']
        exact = ['--domain', config['domain'], '--project', config['project'], '--data-dir', config['dataDir'], 'harness', 'serve', 'dsh']
        assert spawns and all(args == exact for args in spawns), 'CLI arguments differ from approved fixed form'
    else:
        assert not observed, 'default-disabled plugin launched a CLI'
    print(f'{"enabled" if enabled else "disabled"}: clean shutdown; MCP events={[e["event"] for e in observed]}')


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--dsh', default='dsh', help='path to DSH CLI (fixed supported release)')
    args = ap.parse_args()
    if os.name != 'posix':
        ap.error('This synthetic executable fixture requires a POSIX host.')
    dsh = shutil.which(args.dsh)
    if not dsh:
        ap.error('DSH executable not found')
    dsh = str(Path(dsh).absolute())
    with tempfile.TemporaryDirectory(prefix='loretrail-dsh-check-') as tmp:
        root = Path(tmp)
        (root / 'home').mkdir()
        env = os.environ | {'HOME': str(root / 'home'), 'DSH_HOME': str(root / 'dshhome'),
                            'DSH_TELEMETRY_DISABLED': '1',
                            **{f'XDG_{kind.upper()}_HOME': str(root / 'home' / kind)
                               for kind in ('data', 'cache', 'config', 'state')}}
        # Do not inherit account tokens into the live no-model smoke process.
        runtime_env = {k: env[k] for k in ('PATH', 'HOME', 'DSH_HOME', 'LANG', 'LC_ALL', 'TZ',
                                  'DSH_TELEMETRY_DISABLED', 'XDG_DATA_HOME', 'XDG_CACHE_HOME',
                                  'XDG_CONFIG_HOME', 'XDG_STATE_HOME') if k in env}
        version = run(dsh, '--version', env=runtime_env).strip()
        assert version in ('0.3.0-rc.4', '0.3.0-rc.5', '0.4.0-rc.1', '0.4.0-rc.2'), version
        print('DSH:', version)
        packed = subprocess.run(['npm', 'pack', '--ignore-scripts', '--pack-destination', str(root), '--json'],
                                cwd=REPO, env=env, check=True, text=True, capture_output=True)
        package = json.loads(packed.stdout)[0]
        included = {f['path'] for f in package['files']}
        assert {'cordis.patch.yml', 'integrations/dsh/index.js', 'integrations/dsh/connection.js', 'locale/zh.json', 'locale/en.json'} <= included
        run(dsh, 'plugin', '--profile', 'sdk', 'add', str(root / package['filename']), env=env)
        profile = root / 'dshhome' / 'profiles' / 'sdk'
        manifest = json.loads((profile / 'package.json').read_text())
        assert 'dsh-plugin-loretrail' in manifest['dsh']['profile']['bundles']
        dump = run(dsh, '--profile', 'sdk', '--dump-config', env=runtime_env)
        assert 'id: loretrail-knowledge\n  name: dsh-plugin-loretrail\n  config:\n    enabled: false' in dump
        fixture = root / 'fixture directory' / 'loretrail-cli'
        fixture.parent.mkdir()
        fixture.write_text(FIXTURE)
        fixture.chmod(0o700)
        config = {'executable': str(fixture), 'domain': 'demo', 'project': 'synthetic project', 'dataDir': str(root / 'fake data')}
        patch = profile / 'cordis.patch.yml'
        original = patch.read_text()
        try:
            boot(dsh, root, runtime_env, patch, config, fixture, False)
            boot(dsh, root, runtime_env, patch, config, fixture, True)
        finally:
            patch.write_text(original)
        run(dsh, 'plugin', '--profile', 'sdk', 'remove', 'dsh-plugin-loretrail', env=env)
        assert 'dsh-plugin-loretrail' not in json.loads((profile / 'package.json').read_text())['dsh']['profile']['bundles']
        print('Uninstall removed the bundle. Synthetic DSH host smoke PASS.')


if __name__ == '__main__':
    main()
