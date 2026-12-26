import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { readFileSync } from 'node:fs';
import { apply, inject, name, setupSkill, skillName } from './setup.js';

const profile = { name: 'sdk', patchPath: path.resolve('profile directory', 'cordis.patch.yml'), overlayPaths: [] };

test('separate installed setup component publishes the canonical AGENTS body', () => {
  assert.equal(name, 'loretrail-setup-guide');
  assert.deepEqual(inject, ['skills', 'profileContext']);
  const skill = setupSkill(profile);
  assert.equal(skill.name, skillName);
  assert.deepEqual(skill.invocation, { modelInvocable: true, userInvocable: true });
  assert.equal(path.basename(skill.path), 'AGENTS.md');
  assert.ok(skill.content.startsWith(readFileSync(skill.path, 'utf8')));
  assert.ok(skill.content.includes(JSON.stringify(profile.patchPath)));
  assert.ok(skill.content.includes('"profile": "sdk"'));
  assert.ok(skill.content.includes('Do not run `connect`'));
});

test('register only guidance, without accessing settings, shell, MCP or granting', () => {
  const seen = [];
  apply({ skills: { register(skill) { seen.push(skill); } }, profileContext: profile });
  assert.equal(seen.length, 1);
  assert.deepEqual(seen[0], setupSkill(profile));
});

test('do not guess missing/invalid runtime profile facts or expose overlay paths', () => {
  const skill = setupSkill({ name: 'sdk\nmalicious', patchPath: '../other', overlayPaths: ['secret-overlay-path'] });
  assert.ok(skill.content.includes('"profile": null'));
  assert.ok(skill.content.includes('"profilePatch": null'));
  assert.ok(skill.content.includes('"commandLineOverlays": 1'));
  assert.ok(!skill.content.includes('secret-overlay-path'));
  assert.ok(!skill.content.includes('sdk\nmalicious'));
});
