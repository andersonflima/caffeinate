const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { test } = require('node:test');

const script = path.join(__dirname, 'stage-package.sh');

function setup(t, name = 'caffeinate-1.0.1-arm64.dmg') {
  const dir = fs.mkdtempSync(path.join(tmpdir(), 'caffeinate-stage-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const bytes = Buffer.from('synthetic notarized dmg');
  const dmg = path.join(dir, name);
  fs.writeFileSync(dmg, bytes);
  return { dir, dmg, sha: createHash('sha256').update(bytes).digest('hex') };
}

const stage = (tag, sha, dmg, out) => spawnSync('bash', [script, tag, sha, dmg, out], { encoding: 'utf8' });

test('stages a private package: name, bin, os/cpu, restricted access, manifest and files', t => {
  const { dir, dmg, sha } = setup(t);
  const out = path.join(dir, 'package');
  const result = stage('v1.0.1', sha, dmg, out);
  assert.equal(result.status, 0, result.stderr);
  const pkg = JSON.parse(fs.readFileSync(path.join(out, 'package.json'), 'utf8'));
  assert.equal(pkg.name, '@andersonflima/caffeinate');
  assert.equal(pkg.version, '1.0.1');
  assert.deepEqual(pkg.bin, { 'caffeinate-install': 'caffeinate-install.cjs' });
  assert.deepEqual(pkg.os, ['darwin']);
  assert.deepEqual(pkg.cpu, ['arm64']);
  assert.equal(pkg.publishConfig.access, 'restricted');
  assert.equal(pkg.publishConfig.registry, 'https://npm.pkg.github.com');
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(out, 'manifest.json'), 'utf8')), { file: 'caffeinate-1.0.1-arm64.dmg', sha256: sha });
  for (const f of pkg.files) assert.ok(fs.existsSync(path.join(out, f)), `${f} missing from the staged package`);
});

test('a wrong SHA-256 stages nothing', t => {
  const { dir, dmg } = setup(t);
  const out = path.join(dir, 'package');
  const result = stage('v1.0.1', 'a'.repeat(64), dmg, out);
  assert.notEqual(result.status, 0);
  assert.equal(fs.existsSync(out), false);
});

test('a DMG with another name, a bad tag or an uppercase digest is refused', t => {
  const { dir, dmg, sha } = setup(t, 'Caffeinate_1.0.1_aarch64.dmg');
  assert.notEqual(stage('v1.0.1', sha, dmg, path.join(dir, 'a')).status, 0);
  const ok = setup(t);
  assert.notEqual(stage('1.0.1', ok.sha, ok.dmg, path.join(ok.dir, 'b')).status, 0);
  assert.notEqual(stage('v1.0.1', ok.sha.toUpperCase(), ok.dmg, path.join(ok.dir, 'c')).status, 0);
});

test('the tag version must match the DMG name (v1.0.2 with the 1.0.1 DMG is refused)', t => {
  const { dir, dmg, sha } = setup(t);
  assert.notEqual(stage('v1.0.2', sha, dmg, path.join(dir, 'p')).status, 0);
});
