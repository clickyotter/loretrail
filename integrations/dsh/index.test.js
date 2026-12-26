import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { name, inject, Config, apply } from './index.js';

test('native entry exports a real DSH standard schema and is idle by default', () => {
  assert.equal(name, 'loretrail-knowledge');
  assert.deepEqual(inject, ['mcpManager']);
  const validated = Config['~standard'].validate({});
  assert.deepEqual(validated.value, { enabled: false, executable: '', domain: '', project: '', dataDir: '' });
  apply({}, validated.value);
});

test('native entry passes validated config to the read-only registration', () => {
  const executable = path.resolve('example', process.platform === 'win32' ? 'loretrail-cli.exe' : 'loretrail-cli');
  const config = Config({ enabled: true, executable, domain: 'demo', project: 'synthetic' });
  let actual;
  apply({ mcpManager: { register(...args) { actual = args; } } }, config);
  assert.deepEqual(actual, ['loretrail', { transport: 'stdio', command: executable,
    args: ['--domain', 'demo', '--project', 'synthetic', 'harness', 'serve', 'dsh'] }]);
});
