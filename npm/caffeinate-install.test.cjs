const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { test } = require('node:test');
const { install, uninstall, parseArgs, readManifest, ensureNotRunning, isRunningAt, defaultQuit, TEAM_ID } = require('./caffeinate-install.cjs');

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
  assert.equal(await install({ ...options, verify: false, running: () => false, run: fakeRun(options, calls, mountRef) }), destination);
  assert.equal(calls.length, 3);
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Caffeinate.app']);
  assert.deepEqual(fs.readdirSync(destination), ['new']);
});

test('first install (no previous app) works', async t => {
  const options = fixture(t);
  const destination = await install({ ...options, verify: false, running: () => false, run: fakeRun(options, [], {}) });
  assert.deepEqual(fs.readdirSync(destination), ['new']);
});

test('modified DMG aborts before mounting or touching Applications', async t => {
  const options = fixture(t);
  fs.appendFileSync(options.dmg, 'modified');
  await assert.rejects(install({ ...options, verify: false, running: () => false, run: () => assert.fail('unexpected native command') }), /SHA-256 mismatch/);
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
  await assert.rejects(install({ ...options, verify: false, running: () => false, run }), /copy failed/);
  assert.equal(detached, true);
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Caffeinate.app']);
});

test('read-only Applications falls back to the user Applications folder', async t => {
  const options = fixture(t);
  fs.chmodSync(options.applicationsDir, 0o555);
  t.after(() => { try { fs.chmodSync(options.applicationsDir, 0o755); } catch { /* a pasta de teste ja foi apagada */ } });
  if (process.getuid && process.getuid() === 0) return t.skip('root ignores directory modes');
  const destination = await install({ ...options, verify: false, running: () => false, run: fakeRun(options, [], {}) });
  assert.equal(destination, path.join(options.userApplicationsDir, 'Caffeinate.app'));
});

test('--dir never falls back to another folder', async t => {
  const options = fixture(t);
  fs.chmodSync(options.applicationsDir, 0o555);
  t.after(() => { try { fs.chmodSync(options.applicationsDir, 0o755); } catch { /* a pasta de teste ja foi apagada */ } });
  if (process.getuid && process.getuid() === 0) return t.skip('root ignores directory modes');
  await assert.rejects(install({ packageDir: options.packageDir, applicationsDir: options.applicationsDir, verify: false, running: () => false, run: fakeRun(options, [], {}) }), /EACCES|EPERM|permission/i);
  assert.equal(fs.existsSync(options.userApplicationsDir), false);
});

test('uninstall removes only Caffeinate.app, from every given folder, and keeps the rest', t => {
  const options = fixture(t);
  const other = path.join(options.packageDir, 'Other');
  fs.mkdirSync(path.join(options.applicationsDir, 'Caffeinate.app'));
  fs.mkdirSync(path.join(options.applicationsDir, 'Another.app'));
  fs.mkdirSync(path.join(other, 'Caffeinate.app'), { recursive: true });
  const removed = uninstall({ directories: [options.applicationsDir, other, path.join(options.packageDir, 'missing')], launchAgentsDir: path.join(options.packageDir, 'LA') });
  assert.deepEqual(removed.sort(), [path.join(options.applicationsDir, 'Caffeinate.app'), path.join(other, 'Caffeinate.app')].sort());
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Another.app']);
});

test('uninstall with nothing installed removes nothing', t => {
  const options = fixture(t);
  assert.deepEqual(uninstall({ directories: [options.applicationsDir], launchAgentsDir: path.join(options.packageDir, 'LA') }), []);
});

test('option parsing: --dir needs a folder, unknown options fail, env sets the folder', () => {
  assert.deepEqual(parseArgs(['--uninstall', '--dir', '/x']), { uninstall: true, quit: false, dir: '/x', help: false });
  assert.equal(parseArgs(['--quit']).quit, true);
  assert.throws(() => parseArgs(['--dir']), /--dir needs a folder/);
  assert.throws(() => parseArgs(['--bogus']), /Unknown option/);
  assert.equal(parseArgs([]).uninstall, false);
});

test('CLI: --help, --uninstall on an empty --dir, and an unknown option exit as expected', t => {
  if (spawnSync('/usr/bin/pgrep', ['-x', 'caffeinate-tray']).status === 0) return t.skip('Caffeinate is running on this machine');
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

// ---------- verificacao do app preparado (antes de trocar o antigo) ----------
function verifyRun(options, log, { codesignFails = false, spctlFails = false, onSpctl } = {}) {
  const mountRef = {};
  const fake = fakeRun(options, [], mountRef);
  return (command, args) => {
    if (command === '/usr/bin/codesign') {
      log.push('codesign');
      if (codesignFails) throw new Error('codesign: invalid signature');
    } else if (command === '/usr/sbin/spctl') {
      log.push('spctl');
      if (onSpctl) onSpctl();
      if (spctlFails) throw new Error('spctl: rejected');
    } else {
      fake(command, args);
    }
  };
}
const teamOutput = team => ({ status: 0, stdout: '', stderr: `Identifier=com.andersonflima.caffeinate\nTeamIdentifier=${team}\n` });
const oldApp = options => {
  const destination = path.join(options.applicationsDir, 'Caffeinate.app');
  fs.mkdirSync(destination);
  fs.writeFileSync(path.join(destination, 'old'), 'old app');
  return destination;
};

test('the staged app is verified (codesign, Team, spctl) BEFORE the old app is replaced', async t => {
  const options = fixture(t);
  const destination = oldApp(options);
  const log = [];
  const run = verifyRun(options, log, { onSpctl: () => assert.deepEqual(fs.readdirSync(destination), ['old']) });
  await install({ ...options, running: () => false, run, capture: () => teamOutput(TEAM_ID) });
  assert.deepEqual(log, ['codesign', 'spctl']);
  assert.deepEqual(fs.readdirSync(destination), ['new']);
});

test('a bad signature, another Team, no Team (ad hoc) or a Gatekeeper rejection abort and keep the old app', async t => {
  const cases = [
    ['bad signature', { codesignFails: true }, () => teamOutput(TEAM_ID), /invalid signature/],
    ['another team', {}, () => teamOutput('ABCDE12345'), /not signed by the expected Team/],
    ['ad hoc (no Team)', {}, () => ({ status: 0, stdout: '', stderr: 'Signature=adhoc\nTeamIdentifier=not set\n' }), /not signed by the expected Team/],
    ['codesign -dv failing', {}, () => ({ status: 1, stdout: '', stderr: '' }), /not signed by the expected Team/],
    ['gatekeeper rejects', { spctlFails: true }, () => teamOutput(TEAM_ID), /rejected/],
  ];
  for (const [name, flags, cap, message] of cases) {
    const options = fixture(t);
    const destination = oldApp(options);
    await assert.rejects(install({ ...options, running: () => false, run: verifyRun(options, [], flags), capture: cap }), message, name);
    assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Caffeinate.app'], name);
    assert.deepEqual(fs.readdirSync(destination), ['old'], name);
  }
});

// ---------- app em execucao ----------
test('a running Caffeinate refuses the install with a clear message and runs nothing native', async t => {
  const options = fixture(t);
  const destination = oldApp(options);
  await assert.rejects(install({ ...options, verify: false, running: () => true, run: () => assert.fail('unexpected native command') }), /Caffeinate is running\. Quit it.*--quit/);
  assert.deepEqual(fs.readdirSync(destination), ['old']);
});

test('--quit asks the app to quit, waits until it is gone and then installs', async t => {
  const options = fixture(t);
  oldApp(options);
  let polls = 0;
  let asked = 0;
  const running = () => { polls += 1; return polls < 4; };
  const destination = await install({ ...options, verify: false, quit: true, running, quitApp: () => { asked += 1; }, wait: async () => {}, run: fakeRun(options, [], {}) });
  assert.equal(asked, 1);
  assert.deepEqual(fs.readdirSync(destination), ['new']);
});

test('--quit that does not work in time fails and keeps the old app', async t => {
  const options = fixture(t);
  const destination = oldApp(options);
  await assert.rejects(install({ ...options, verify: false, quit: true, running: () => true, quitApp: () => {}, wait: async () => {}, run: () => assert.fail('unexpected native command') }), /did not quit in time/);
  assert.deepEqual(fs.readdirSync(destination), ['old']);
});

test('not running: ensureNotRunning does nothing', async () => {
  await ensureNotRunning({ quit: false, appPaths: ['/a/Caffeinate.app'], running: () => false });
});

// ---------- desinstalar tambem tira o LaunchAgent ----------
function launchAgent(dir, name, label, appPath) {
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, name), `<?xml version="1.0"?><plist><dict><key>Label</key><string>${label}</string><key>ProgramArguments</key><array><string>${appPath}/Contents/MacOS/caffeinate-tray</string></array></dict></plist>`);
}

test('uninstall also removes the start-at-login LaunchAgent that points at the app (and unloads it), keeping other agents', t => {
  const options = fixture(t);
  const app = path.join(options.applicationsDir, 'Caffeinate.app');
  fs.mkdirSync(app);
  const agents = path.join(options.packageDir, 'LaunchAgents');
  launchAgent(agents, 'Caffeinate.plist', 'Caffeinate', app);
  launchAgent(agents, 'Other.plist', 'Other', '/Applications/Other.app');
  const calls = [];
  const removed = uninstall({ directories: [options.applicationsDir], launchAgentsDir: agents, uid: 501, run: (command, args) => { calls.push([command, ...args]); throw new Error('not loaded'); } });
  assert.deepEqual(removed.sort(), [app, path.join(agents, 'Caffeinate.plist')].sort());
  assert.deepEqual(fs.readdirSync(agents), ['Other.plist']);
  assert.deepEqual(calls, [['/bin/launchctl', 'bootout', 'gui/501/Caffeinate']]);
});

test('uninstall with no LaunchAgents folder still works', t => {
  const options = fixture(t);
  fs.mkdirSync(path.join(options.applicationsDir, 'Caffeinate.app'));
  assert.equal(uninstall({ directories: [options.applicationsDir], launchAgentsDir: path.join(options.packageDir, 'nao-existe') }).length, 1);
});

// ---------- rollback numa troca que falha ----------
test('a swap that fails after the old app was moved aside rolls back: the old app is restored and no staging folder is left', async t => {
  const options = fixture(t);
  const destination = oldApp(options);
  const original = fs.renameSync;
  let renames = 0;
  fs.renameSync = (from, to) => {
    renames += 1;
    if (renames === 2) throw Object.assign(new Error('rename failed'), { code: 'EIO' }); // 1 = app antigo para o lado; 2 = app novo para o lugar
    return original(from, to);
  };
  try {
    await assert.rejects(install({ ...options, verify: false, running: () => false, run: fakeRun(options, [], {}) }), /rename failed/);
  } finally {
    fs.renameSync = original;
  }
  assert.equal(renames, 3); // o terceiro e o rollback (app antigo de volta ao lugar)
  assert.deepEqual(fs.readdirSync(options.applicationsDir), ['Caffeinate.app']);
  assert.deepEqual(fs.readdirSync(destination), ['old']);
  assert.equal(fs.readFileSync(path.join(destination, 'old'), 'utf8'), 'old app');
});

// ---------- os argumentos exatos da verificacao ----------
test('the staged-app verification uses the exact codesign (--verify --deep --strict) and spctl (--assess --type execute) arguments, on the staged copy next to the destination', async t => {
  const options = fixture(t);
  const seen = [];
  const mountRef = {};
  const fake = fakeRun(options, [], mountRef);
  const run = (command, args) => {
    if (command === '/usr/bin/codesign' || command === '/usr/sbin/spctl') seen.push([command, ...args]);
    else fake(command, args);
  };
  await install({ ...options, running: () => false, run, capture: () => teamOutput(TEAM_ID) });
  assert.equal(seen.length, 2);
  const [[codesign, ...codesignArgs], [spctl, ...spctlArgs]] = seen;
  assert.equal(codesign, '/usr/bin/codesign');
  assert.deepEqual(codesignArgs.slice(0, 3), ['--verify', '--deep', '--strict']);
  assert.equal(spctl, '/usr/sbin/spctl');
  assert.deepEqual(spctlArgs.slice(0, 4), ['--assess', '--type', 'execute', '--verbose=2']);
  for (const staged of [codesignArgs[3], spctlArgs[4]]) {
    assert.equal(path.dirname(path.dirname(staged)), options.applicationsDir);
    assert.match(path.basename(path.dirname(staged)), /^\.caffeinate-/);
    assert.equal(path.basename(staged), 'Caffeinate.app');
  }
});

// ---------- app aberto: so conta a copia que esta na pasta de destino ----------
function psStub(processes) {
  return (command, args) => {
    if (command === '/usr/bin/pgrep') return processes.length ? { status: 0, stdout: `${processes.map(p => p.pid).join('\n')}\n`, stderr: '' } : { status: 1, stdout: '', stderr: '' };
    if (command === '/bin/ps') return { status: 0, stdout: `${processes.find(p => p.pid === args[1]).command}\n`, stderr: '' };
    throw new Error(`unexpected ${command}`);
  };
}

test('isRunningAt: only an instance whose executable is inside one of the given apps counts', () => {
  const target = '/tmp/x/Applications/Caffeinate.app';
  assert.equal(isRunningAt([target], psStub([])), false);
  assert.equal(isRunningAt([target], psStub([{ pid: '10', command: '/Users/me/Applications/Caffeinate.app/Contents/MacOS/caffeinate-tray' }])), false);
  assert.equal(isRunningAt([target], psStub([{ pid: '10', command: `${target}/Contents/MacOS/caffeinate-tray` }])), true);
  assert.equal(isRunningAt([target], psStub([
    { pid: '10', command: '/Users/me/Applications/Caffeinate.app/Contents/MacOS/caffeinate-tray' },
    { pid: '11', command: `${target}/Contents/MacOS/caffeinate-tray --x` },
  ])), true);
  assert.equal(isRunningAt([target], psStub([{ pid: '12', command: `${target}.bak/Contents/MacOS/caffeinate-tray` }])), false, 'a sibling folder with the same prefix is not the target');
  assert.equal(isRunningAt(['/a/Caffeinate.app', target], psStub([{ pid: '13', command: `${target}/Contents/MacOS/caffeinate-tray` }])), true);
});

test('install into a temp folder is not blocked by a Caffeinate running from ANOTHER place', async t => {
  const options = fixture(t);
  const other = psStub([{ pid: '10', command: '/Users/me/Applications/Caffeinate.app/Contents/MacOS/caffeinate-tray' }]);
  const destination = await install({ ...options, verify: false, capture: other, run: fakeRun(options, [], {}) });
  assert.equal(destination, path.join(options.applicationsDir, 'Caffeinate.app'));
});

test('install is refused when the running instance is the one in the destination, and --quit targets exactly that app path', async t => {
  const options = fixture(t);
  const destination = path.join(options.applicationsDir, 'Caffeinate.app');
  fs.mkdirSync(destination);
  let alive = true;
  const stub = psStub([{ pid: '77', command: `${destination}/Contents/MacOS/caffeinate-tray` }]);
  const capture = (command, args) => (alive ? stub(command, args) : { status: 1, stdout: '', stderr: '' });
  await assert.rejects(install({ ...options, verify: false, capture, run: () => assert.fail('unexpected native command') }), /Caffeinate is running/);
  const asked = [];
  await install({ ...options, verify: false, quit: true, capture, wait: async () => {}, quitApp: appPaths => { asked.push(appPaths); alive = false; }, run: fakeRun(options, [], {}) });
  assert.deepEqual(asked, [[destination]]);
});

test('uninstall asks about every given folder (appPaths) before removing', async () => {
  const seen = [];
  await ensureNotRunning({ quit: false, appPaths: ['/a/Caffeinate.app', '/b/Caffeinate.app'], running: appPaths => { seen.push(appPaths); return false; } });
  assert.deepEqual(seen, [['/a/Caffeinate.app'], ['/b/Caffeinate.app']]);
});

// ---------- --quit so fecha as copias abertas ----------
test('with two folders (uninstall) --quit asks to quit ONLY the copy that is open, and waits for it', async () => {
  const open = new Set(['/a/Caffeinate.app']);
  const asked = [];
  await ensureNotRunning({
    quit: true,
    appPaths: ['/a/Caffeinate.app', '/b/Caffeinate.app'],
    running: ([appPath]) => open.has(appPath),
    quitApp: appPaths => { asked.push(appPaths); open.clear(); },
    wait: async () => {},
  });
  assert.deepEqual(asked, [['/a/Caffeinate.app']]);
});

test('nothing open: --quit asks nobody', async () => {
  await ensureNotRunning({ quit: true, appPaths: ['/a/Caffeinate.app'], running: () => false, quitApp: () => assert.fail('nobody to quit'), wait: async () => {} });
});

test('defaultQuit sends one osascript per path, by the app PATH (not the bundle id), and strips quotes from the path', () => {
  const calls = [];
  defaultQuit(['/Applications/Caffeinate.app', '/tmp/we"ird/Caffeinate.app'], (command, args) => { calls.push([command, ...args]); return { status: 0, stdout: '', stderr: '' }; });
  assert.deepEqual(calls, [
    ['/usr/bin/osascript', '-e', 'tell application "/Applications/Caffeinate.app" to quit'],
    ['/usr/bin/osascript', '-e', 'tell application "/tmp/weird/Caffeinate.app" to quit'],
  ]);
});

// ---------- caminho canonico ----------
test('isRunningAt matches an equivalent path through a symlink (the real path of the process vs the target)', t => {
  const options = fixture(t);
  const real = path.join(options.packageDir, 'real', 'Caffeinate.app');
  fs.mkdirSync(path.join(real, 'Contents', 'MacOS'), { recursive: true });
  const link = path.join(options.packageDir, 'link');
  fs.symlinkSync(path.join(options.packageDir, 'real'), link);
  const viaLink = path.join(link, 'Caffeinate.app');
  // o processo foi aberto pelo caminho real e o destino e dado pelo symlink, e o inverso
  assert.equal(isRunningAt([viaLink], psStub([{ pid: '1', command: `${real}/Contents/MacOS/caffeinate-tray` }])), true);
  assert.equal(isRunningAt([real], psStub([{ pid: '1', command: `${viaLink}/Contents/MacOS/caffeinate-tray` }])), true);
  assert.equal(isRunningAt([path.join(options.packageDir, 'other', 'Caffeinate.app')], psStub([{ pid: '1', command: `${real}/Contents/MacOS/caffeinate-tray` }])), false);
});
