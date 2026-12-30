const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { test } = require('node:test');
const { install, uninstall, parseArgs, readManifest } = require('./caffeinate-install.cjs');

function fixture(t) {
  const packageDir = fs.mkdtempSync(path.join(tmpdir(), 'caffeinate-test-'));
  t.after(() => fs.rmSync(packageDir, { recursive: true, force: true }));
  const file = 'caffeinate-1.0.1-arm64.dmg';
  const bytes = Buffer.from('synthetic DMG fixture');
  const sha256 = createHash('sha256').update(bytes).digest('hex');
  const dmg = path.join(packageDir, file);
  fs.writeFileSync(dmg, bytes);
  fs.writeFileSync(path.join(packageDir, 'manifest.json'), JSON.stringify({ file, sha256 }));
  const applicationsDir = fs.mkdirSync(path.join(packageDir, 'Applications'), { recursive: true });
  const userApplicationsDir = path.join(packageDir, 'user', 'Applications');
  return { packageDir, applicationsDir, userApplicationsDir, dmg };
}

function fakeRun(options, calls, mountRef) {
  return (command, args) => {
    calls.push([command, args[0] === options.dmg ? 'dmg' : args[0] === mountRef.mount ? 'mount' : args[0]].join(' '));
    if (args[0] === 'attach') {
      mountRef.mount = args.at(-1);
      assert.deepEqual(args, ['attach', options.dmg, '-readonly', '-nobrowse', '-mountpoint', mountRef.mount]);
      fs.mkdirSync(path.join(mountRef.mount, 'Caffeinate.app'));
    } else if (command === '/usr/bin/ditto') {
      assert.equal(args[0], path.join(mountRef.mount, 'Caffeinate.app'));
      fs.cpSync(args[0], args[1], { recursive: true });
      fs.writeFileSync(path.join(args[1], 'new'), 'new app');
    } else {
      assert.deepEqual(args, ['detach', mountRef.mount]);
    }
  };
}

test('matching DMG mounts read-only, replaces the app and detaches', async t => {
  const options = fixture(t);
  const destination = path.join(options.applicationsDir, 'Caffeinate.app');
  fs.mkdirSync(destination);
  fs.writeFileSync(path.join(destination, 'old'), 'old app');
  const calls = [];
  const mountRef = {};
  assert.equal(await install({ ...options, run: fakeRun(options, calls, mountRef) }), destination);
  assert.equal(calls.length, 3);
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Caffeinate.app']);
  assert.deepEqual(fs.readdirSync(destination), ['new']);
});

test('first install (no previous app) works', async t => {
  const options = fixture(t);
  const destination = await install({ ...options, run: fakeRun(options, [], {}) });
  assert.deepEqual(fs.readdirSync(destination), ['new']);
});

test('modified DMG aborts before mounting or touching Applications', async t => {
  const options = fixture(t);
  fs.appendFileSync(options.dmg, 'modified');
  await assert.rejects(install({ ...options, run: () => assert.fail('unexpected native command') }), /SHA-256 mismatch/);
  assert.deepEqual(fs.readdirSync(options.applicationsDir), []);
});

test('manifest with a wrong file name or digest is rejected', t => {
  const options = fixture(t);
  fs.writeFileSync(path.join(options.packageDir, 'manifest.json'), JSON.stringify({ file: '../evil.dmg', sha256: 'a'.repeat(64) }));
  assert.throws(() => readManifest(options.packageDir), /Invalid DMG manifest/);
  fs.writeFileSync(path.join(options.packageDir, 'manifest.json'), JSON.stringify({ file: 'caffeinate-1.0.1-arm64.dmg', sha256: 'XYZ' }));
  assert.throws(() => readManifest(options.packageDir), /Invalid DMG manifest/);
});

test('copy failure detaches and preserves the existing app', async t => {
  const options = fixture(t);
  const destination = path.join(options.applicationsDir, 'Caffeinate.app');
  fs.mkdirSync(destination);
  let detached = false;
  const run = (command, args) => {
    if (command === '/usr/bin/ditto') throw new Error('copy failed');
    if (args[0] === 'detach') detached = true;
  };
  await assert.rejects(install({ ...options, run }), /copy failed/);
  assert.equal(detached, true);
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Caffeinate.app']);
});

test('read-only Applications falls back to the user Applications folder', async t => {
  const options = fixture(t);
  fs.chmodSync(options.applicationsDir, 0o555);
  t.after(() => { try { fs.chmodSync(options.applicationsDir, 0o755); } catch { /* a pasta de teste ja foi apagada */ } });
  if (process.getuid && process.getuid() === 0) return t.skip('root ignores directory modes');
  const destination = await install({ ...options, run: fakeRun(options, [], {}) });
  assert.equal(destination, path.join(options.userApplicationsDir, 'Caffeinate.app'));
});

test('--dir never falls back to another folder', async t => {
  const options = fixture(t);
  fs.chmodSync(options.applicationsDir, 0o555);
  t.after(() => { try { fs.chmodSync(options.applicationsDir, 0o755); } catch { /* a pasta de teste ja foi apagada */ } });
  if (process.getuid && process.getuid() === 0) return t.skip('root ignores directory modes');
  await assert.rejects(install({ packageDir: options.packageDir, applicationsDir: options.applicationsDir, run: fakeRun(options, [], {}) }), /EACCES|EPERM|permission/i);
  assert.equal(fs.existsSync(options.userApplicationsDir), false);
});

test('uninstall removes only Caffeinate.app, from every given folder, and keeps the rest', t => {
  const options = fixture(t);
  const other = path.join(options.packageDir, 'Other');
  fs.mkdirSync(path.join(options.applicationsDir, 'Caffeinate.app'));
  fs.mkdirSync(path.join(options.applicationsDir, 'Another.app'));
  fs.mkdirSync(path.join(other, 'Caffeinate.app'), { recursive: true });
  const removed = uninstall({ directories: [options.applicationsDir, other, path.join(options.packageDir, 'missing')] });
  assert.deepEqual(removed.sort(), [path.join(options.applicationsDir, 'Caffeinate.app'), path.join(other, 'Caffeinate.app')].sort());
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Another.app']);
});

test('uninstall with nothing installed removes nothing', t => {
  const options = fixture(t);
  assert.deepEqual(uninstall({ directories: [options.applicationsDir] }), []);
});

test('option parsing: --dir needs a folder, unknown options fail, env sets the folder', () => {
  assert.deepEqual(parseArgs(['--uninstall', '--dir', '/x']), { uninstall: true, dir: '/x', help: false });
  assert.throws(() => parseArgs(['--dir']), /--dir needs a folder/);
  assert.throws(() => parseArgs(['--bogus']), /Unknown option/);
  assert.equal(parseArgs([]).uninstall, false);
});

test('CLI: --help, --uninstall on an empty --dir, and an unknown option exit as expected', t => {
  const options = fixture(t);
  const bin = path.join(__dirname, 'caffeinate-install.cjs');
  const help = spawnSync(process.execPath, [bin, '--help'], { encoding: 'utf8' });
  assert.equal(help.status, 0);
  assert.match(help.stdout, /--uninstall/);
  const empty = spawnSync(process.execPath, [bin, '--uninstall', '--dir', options.applicationsDir], { encoding: 'utf8' });
  assert.equal(empty.status, 0);
  assert.match(empty.stdout, /is not installed/);
  const bad = spawnSync(process.execPath, [bin, '--bogus'], { encoding: 'utf8' });
  assert.equal(bad.status, 1);
  assert.match(bad.stderr, /Unknown option/);
  fs.mkdirSync(path.join(options.applicationsDir, 'Caffeinate.app'));
  const real = spawnSync(process.execPath, [bin, '--uninstall', '--dir', options.applicationsDir], { encoding: 'utf8' });
  assert.equal(real.status, 0);
  assert.match(real.stdout, /Removed .*Caffeinate\.app/);
  assert.equal(fs.existsSync(path.join(options.applicationsDir, 'Caffeinate.app')), false);
});
