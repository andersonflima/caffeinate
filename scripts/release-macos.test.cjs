const assert = require('node:assert/strict');
const fs = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { test } = require('node:test');

const script = fs.readFileSync(path.join(__dirname, 'release-macos.sh'), 'utf8');
const git = (cwd, ...args) => {
  const r = spawnSync('git', args, { cwd, encoding: 'utf8', env: { ...process.env, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t', GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' } });
  assert.equal(r.status, 0, `${args.join(' ')}: ${r.stderr}`);
  return r.stdout.trim();
};

// origin (bare) + clone com scripts/release-macos.sh; main tem v1.0.0, uma branch lateral tem v9.9.9 (fora de main)
function repo(t) {
  const dir = fs.mkdtempSync(path.join(tmpdir(), 'caffeinate-release-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const origin = path.join(dir, 'origin.git');
  const work = path.join(dir, 'work');
  git(dir, 'init', '-q', '--bare', '-b', 'main', origin);
  git(dir, 'clone', '-q', origin, work);
  git(work, 'checkout', '-q', '-b', 'main');
  fs.mkdirSync(path.join(work, 'scripts'));
  fs.writeFileSync(path.join(work, 'scripts', 'release-macos.sh'), script, { mode: 0o755 });
  fs.writeFileSync(path.join(work, 'Cargo.toml'), '[workspace.package]\nversion = "1.0.0"\n');
  git(work, 'add', '-A');
  git(work, 'commit', '-q', '-m', 'main');
  git(work, 'tag', '-a', 'v1.0.0', '-m', 'v1.0.0');
  git(work, 'push', '-q', 'origin', 'main', '--tags');
  git(work, 'checkout', '-q', '-b', 'lateral');
  fs.writeFileSync(path.join(work, 'x'), 'fora de main');
  git(work, 'add', '-A');
  git(work, 'commit', '-q', '-m', 'lateral');
  git(work, 'tag', '-a', 'v9.9.9', '-m', 'v9.9.9');
  git(work, 'checkout', '-q', 'main');
  return work;
}
const guard = (work, tag) => spawnSync('bash', [path.join(work, 'scripts', 'release-macos.sh'), tag], { cwd: work, encoding: 'utf8', env: { ...process.env, RELEASE_CHECK_ONLY: '1' } });

test('a tag that is an ancestor of origin/main passes the guard', t => {
  const r = guard(repo(t), 'v1.0.0');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /ancestor of origin\/main/);
});

test('a tag outside origin/main is refused', t => {
  const r = guard(repo(t), 'v9.9.9');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /not an ancestor of origin\/main/);
});

test('a missing tag, a malformed tag and a missing tag argument are refused', t => {
  const work = repo(t);
  assert.equal(guard(work, 'v2.0.0').status, 1);
  assert.match(guard(work, 'v2.0.0').stderr, /not found locally/);
  assert.equal(guard(work, '1.0.0').status, 1);
  const none = spawnSync('bash', [path.join(work, 'scripts', 'release-macos.sh')], { cwd: work, encoding: 'utf8', env: { ...process.env, RELEASE_CHECK_ONLY: '1' } });
  assert.notEqual(none.status, 0);
});

test('without the check-only switch the script refuses to run outside an Apple Silicon Mac (CI/Linux)', t => {
  if (process.platform === 'darwin' && process.arch === 'arm64') return t.skip('this is an Apple Silicon Mac');
  const work = repo(t);
  const r = spawnSync('bash', [path.join(work, 'scripts', 'release-macos.sh'), 'v1.0.0'], { cwd: work, encoding: 'utf8' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Apple Silicon/);
});
