import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { connection, register } from './connection.js';

const executable = path.resolve('fixture directory', process.platform === 'win32' ? 'loretrail-cli.exe' : 'loretrail-cli');
const valid = { enabled: true, executable, domain: 'demo', project: '上传 服务' };

test('installation and disabled configuration do not launch or register anything', () => {
  assert.equal(connection({}), null);
  assert.equal(connection({ ...valid, enabled: false }), null);
  register({}, { enabled: false });
});
test('only fixed read-only stdio command, no shell or mutable flags', () => {
  assert.deepEqual(connection(valid), {
    transport: 'stdio', command: executable,
    args: ['--domain', 'demo', '--project', '上传 服务', 'harness', 'serve', 'dsh'],
  });
});
test('custom data root matches the separately granted database', () => {
  const dataDir = path.resolve('data directory');
  assert.deepEqual(connection({ ...valid, dataDir }).args,
    ['--domain', 'demo', '--project', valid.project, '--data-dir', dataDir, 'harness', 'serve', 'dsh']);
});
test('requires explicit domain, project and absolute executable', () => {
  for (const input of [{ executable: '' }, { executable: 'loretrail-cli' },
    { executable: path.resolve('other') }, { domain: '' }, { domain: '../other' },
    { domain: 'con' }, { domain: 'com1' }, { project: '' }, { project: '--sessions' },
    { dataDir: '../existing' }]) assert.throws(() => connection({ ...valid, ...input }), /LoreTrail:/);
});
test('rejects control characters and credential substitution in all literals', () => {
  for (const input of [{ project: 'X\nY' }, { project: '${credential:KEY}' },
    { dataDir: path.resolve('${credential:KEY}') },
    { executable: path.resolve('${credential:KEY}', path.basename(executable)) }]) {
    assert.throws(() => connection({ ...valid, ...input }), /LoreTrail:/);
  }
});
test('registers only one native MCP Manager server and preserves conflicts', () => {
  const calls = [];
  register({ mcpManager: { register(...args) { calls.push(args); } } }, valid);
  assert.deepEqual(calls, [['loretrail', connection(valid)]]);
  assert.throws(() => register({ mcpManager: { register() { throw Error('duplicate server'); } } }, valid), /duplicate server/);
});
