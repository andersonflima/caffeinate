#!/usr/bin/env node
// caffeinate-install: instala, atualiza ou remove o app Caffeinate (notarizado, Apple Silicon) que vem dentro do pacote npm privado @andersonflima/caffeinate.
//   caffeinate-install                  instala ou atualiza Caffeinate.app em /Applications (ou ~/Applications se /Applications nao for gravavel)
//   caffeinate-install --dir <pasta>    usa SO essa pasta (testes e instalacoes portateis); tambem CAFFEINATE_APPLICATIONS_DIR
//   caffeinate-install --uninstall      remove Caffeinate.app (so o app; as regras e os dados do usuario ficam)
// Antes de montar o DMG confere o SHA-256 do manifest.json (o do release). Nada e feito se nao conferir.
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const { homedir } = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const APP = 'Caffeinate.app';

function readManifest(packageDir) {
  const { file, sha256 } = JSON.parse(fs.readFileSync(path.join(packageDir, 'manifest.json'), 'utf8'));
  if (!/^caffeinate-\d+\.\d+\.\d+-arm64\.dmg$/.test(file) || !/^[a-f0-9]{64}$/.test(sha256)) {
    throw new Error('Invalid DMG manifest.');
  }
  return { file, sha256 };
}

async function install({ packageDir, applicationsDir, userApplicationsDir, run = execFileSync }) {
  const { file, sha256 } = readManifest(packageDir);
  const dmg = path.join(packageDir, file);
  const hash = createHash('sha256');
  for await (const chunk of fs.createReadStream(dmg)) hash.update(chunk);
  if (hash.digest('hex') !== sha256) throw new Error('DMG SHA-256 mismatch. Installation aborted.');

  let stage;
  try {
    stage = fs.mkdtempSync(path.join(applicationsDir, '.caffeinate-'));
  } catch (error) {
    if (!userApplicationsDir || !['EACCES', 'EPERM', 'EROFS'].includes(error.code)) throw error;
    fs.mkdirSync(userApplicationsDir, { recursive: true });
    applicationsDir = userApplicationsDir;
    stage = fs.mkdtempSync(path.join(applicationsDir, '.caffeinate-'));
  }

  const mount = path.join(stage, 'volume');
  const stagedApp = path.join(stage, APP);
  const previousApp = path.join(stage, 'previous.app');
  const destination = path.join(applicationsDir, APP);
  let mounted = false;
  let keepBackup = false;
  try {
    fs.mkdirSync(mount);
    run('/usr/bin/hdiutil', ['attach', dmg, '-readonly', '-nobrowse', '-mountpoint', mount], { stdio: 'inherit' });
    mounted = true;
    run('/usr/bin/ditto', [path.join(mount, APP), stagedApp], { stdio: 'inherit' });
    run('/usr/bin/hdiutil', ['detach', mount], { stdio: 'inherit' });
    mounted = false;

    try {
      fs.renameSync(destination, previousApp);
      keepBackup = true;
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
    }
    try {
      fs.renameSync(stagedApp, destination);
    } catch (error) {
      if (keepBackup) {
        fs.renameSync(previousApp, destination);
        keepBackup = false;
      }
      throw error;
    }
    keepBackup = false;
    return destination;
  } finally {
    if (mounted) run('/usr/bin/hdiutil', ['detach', mount], { stdio: 'inherit' });
    if (!keepBackup) fs.rmSync(stage, { recursive: true, force: true });
  }
}

// remove Caffeinate.app de cada pasta dada; devolve as que removeu. Nao toca em regras nem dados do usuario.
function uninstall({ directories }) {
  const removed = [];
  for (const dir of directories) {
    const app = path.join(dir, APP);
    if (!fs.existsSync(app)) continue;
    fs.rmSync(app, { recursive: true, force: true });
    removed.push(app);
  }
  return removed;
}

function parseArgs(argv) {
  const options = { uninstall: false, dir: process.env.CAFFEINATE_APPLICATIONS_DIR || '', help: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--uninstall') options.uninstall = true;
    else if (arg === '--help' || arg === '-h') options.help = true;
    else if (arg === '--dir') {
      options.dir = argv[i + 1] || '';
      i += 1;
      if (!options.dir) throw new Error('--dir needs a folder.');
    } else throw new Error(`Unknown option: ${arg}`);
  }
  return options;
}

const HELP = `caffeinate-install [--dir <folder>] [--uninstall]
  (no option)   install or update ${APP} in /Applications (or ~/Applications when /Applications is not writable)
  --dir         use only this folder (also CAFFEINATE_APPLICATIONS_DIR)
  --uninstall   remove ${APP}; your rules and data are kept
`;

if (require.main === module) {
  (async () => {
    const options = parseArgs(process.argv.slice(2));
    if (options.help) {
      process.stdout.write(HELP);
      return;
    }
    const userApplicationsDir = path.join(homedir(), 'Applications');
    if (options.uninstall) {
      const directories = options.dir ? [options.dir] : ['/Applications', userApplicationsDir];
      const removed = uninstall({ directories });
      console.log(removed.length ? removed.map(item => `Removed ${item}`).join('\n') : `${APP} is not installed.`);
      return;
    }
    if (process.platform !== 'darwin' || process.arch !== 'arm64') {
      throw new Error('caffeinate-install requires macOS and an arm64 Node.js runtime.');
    }
    const destination = await install(options.dir
      ? { packageDir: __dirname, applicationsDir: options.dir }
      : { packageDir: __dirname, applicationsDir: '/Applications', userApplicationsDir });
    console.log(`Installed ${destination}`);
  })().catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}

module.exports = { install, uninstall, parseArgs, readManifest };
