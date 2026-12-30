#!/usr/bin/env node
// caffeinate-install: instala, atualiza ou remove o app Caffeinate (notarizado, Apple Silicon) que vem dentro do pacote npm privado @andersonflima/caffeinate.
//   caffeinate-install                  instala ou atualiza Caffeinate.app em /Applications (ou ~/Applications se /Applications nao for gravavel)
//   caffeinate-install --dir <pasta>    usa SO essa pasta (testes e instalacoes portateis); tambem CAFFEINATE_APPLICATIONS_DIR
//   caffeinate-install --quit           se o Caffeinate estiver aberto, pede para ele fechar antes da troca (sem esta opcao, recusa com uma mensagem clara)
//   caffeinate-install --uninstall      remove Caffeinate.app e o item de abrir ao iniciar a sessao (LaunchAgent); as regras e os dados do usuario ficam
// Antes de montar o DMG confere o SHA-256 do manifest.json (o do release). Nada e feito se nao conferir.
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const { homedir } = require('node:os');
const path = require('node:path');
const { execFileSync, spawnSync } = require('node:child_process');

const APP = 'Caffeinate.app';
const TEAM_ID = 'W395FZKTJ7'; // Developer ID Team do dono: o app instalado tem de ser assinado por ele
const PROCESS = 'caffeinate-tray'; // mainBinaryName do app (src-tauri/tauri.conf.json)

function capture(command, args) {
  const result = spawnSync(command, args, { encoding: 'utf8' });
  return { status: result.status, stdout: result.stdout || '', stderr: result.stderr || '' };
}

// o app novo, ja copiado para a pasta de preparo e ANTES de trocar o antigo: assinatura valida, assinado pelo Team esperado e aceito pelo Gatekeeper (notarizado)
function verifyStagedApp(stagedApp, { run, capture: cap }) {
  run('/usr/bin/codesign', ['--verify', '--deep', '--strict', stagedApp], { stdio: 'inherit' });
  const shown = cap('/usr/bin/codesign', ['-dv', '--verbose=2', stagedApp]);
  const team = /^TeamIdentifier=(\S+)$/m.exec(`${shown.stdout}\n${shown.stderr}`);
  if (shown.status !== 0 || !team || team[1] !== TEAM_ID) {
    throw new Error(`The app is not signed by the expected Team (${TEAM_ID}). Installation aborted.`);
  }
  run('/usr/sbin/spctl', ['--assess', '--type', 'execute', '--verbose=2', stagedApp], { stdio: 'inherit' });
}

// caminho canonico (resolve symlinks, ex. /var/folders -> /private/var); se nao existir, o proprio caminho
function real(p) {
  try {
    return fs.realpathSync(p);
  } catch {
    return path.resolve(p);
  }
}

// o Caffeinate esta aberto A PARTIR de uma destas pastas de app? (pgrep pelo nome do processo + o caminho CANONICO do app de cada um, tirado do executavel: outra copia aberta em outro lugar
// nao conta, e um caminho equivalente por symlink conta)
function isRunningAt(appPaths, cap = capture) {
  const found = cap('/usr/bin/pgrep', ['-x', PROCESS]);
  if (found.status !== 0) return false;
  const targets = new Set(appPaths.map(real));
  for (const pid of found.stdout.split(/\s+/).filter(item => /^\d+$/.test(item))) {
    const command = cap('/bin/ps', ['-p', pid, '-o', 'command=']).stdout.trim();
    const marker = '/Contents/MacOS/';
    const at = command.indexOf(marker);
    if (at < 0) continue;
    if (targets.has(real(command.slice(0, at)))) return true;
  }
  return false;
}

// fecha o app em execucao: recusa (padrao) ou, com --quit, pede para sair SO as copias que estao abertas (nao as outras pastas dadas) e espera ate ~10 s
async function ensureNotRunning({ quit, appPaths, running = isRunningAt, quitApp = defaultQuit, wait = ms => new Promise(r => setTimeout(r, ms)) }) {
  const open = appPaths.filter(appPath => running([appPath]));
  if (open.length === 0) return;
  if (!quit) {
    throw new Error('Caffeinate is running. Quit it from its menu-bar icon and run this again, or run caffeinate-install --quit.');
  }
  quitApp(open);
  for (let i = 0; i < 20; i += 1) {
    await wait(500);
    if (!appPaths.some(appPath => running([appPath]))) return;
  }
  throw new Error('Caffeinate did not quit in time. Quit it manually and run this again.');
}

function defaultQuit(appPaths, cap = capture) {
  for (const appPath of appPaths) {
    cap('/usr/bin/osascript', ['-e', `tell application "${appPath.replace(/["\\]/g, '')}" to quit`]);
  }
}


function readManifest(packageDir) {
  const { file, sha256 } = JSON.parse(fs.readFileSync(path.join(packageDir, 'manifest.json'), 'utf8'));
  if (!/^caffeinate-\d+\.\d+\.\d+-arm64\.dmg$/.test(file) || !/^[a-f0-9]{64}$/.test(sha256)) {
    throw new Error('Invalid DMG manifest.');
  }
  return { file, sha256 };
}

async function install({ packageDir, applicationsDir, userApplicationsDir, run = execFileSync, capture: cap = capture, verify = true, quit = false, running = appPaths => isRunningAt(appPaths, cap), quitApp, wait }) {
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
    await ensureNotRunning({ quit, appPaths: [destination], running, ...(quitApp ? { quitApp } : {}), ...(wait ? { wait } : {}) });
    fs.mkdirSync(mount);
    run('/usr/bin/hdiutil', ['attach', dmg, '-readonly', '-nobrowse', '-mountpoint', mount], { stdio: 'inherit' });
    mounted = true;
    run('/usr/bin/ditto', [path.join(mount, APP), stagedApp], { stdio: 'inherit' });
    run('/usr/bin/hdiutil', ['detach', mount], { stdio: 'inherit' });
    mounted = false;
    if (verify) verifyStagedApp(stagedApp, { run, capture: cap });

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

// remove Caffeinate.app de cada pasta dada e o LaunchAgent de "abrir ao iniciar a sessao" que aponta para ele; devolve o que removeu. Nao toca em regras nem dados do usuario.
// O LaunchAgent (~/Library/LaunchAgents/*.plist) e achado pelo caminho do app dentro do plist; `launchctl bootout` e tentado (sem erro se nao estiver carregado).
function uninstall({ directories, launchAgentsDir = path.join(homedir(), 'Library', 'LaunchAgents'), run = execFileSync, uid = process.getuid ? process.getuid() : 0 }) {
  const removed = [];
  for (const dir of directories) {
    const app = path.join(dir, APP);
    if (!fs.existsSync(app)) continue;
    fs.rmSync(app, { recursive: true, force: true });
    removed.push(app);
  }
  const needles = directories.map(dir => `${path.join(dir, APP)}/Contents/MacOS/`);
  let entries = [];
  try {
    entries = fs.readdirSync(launchAgentsDir).filter(name => name.endsWith('.plist'));
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }
  for (const name of entries) {
    const plist = path.join(launchAgentsDir, name);
    const text = fs.readFileSync(plist, 'utf8');
    if (!needles.some(needle => text.includes(needle))) continue;
    const label = /<key>Label<\/key>\s*<string>([^<]+)<\/string>/.exec(text);
    if (label) {
      try {
        run('/bin/launchctl', ['bootout', `gui/${uid}/${label[1]}`], { stdio: 'ignore' });
      } catch {
        // nao estava carregado: nada a descarregar
      }
    }
    fs.rmSync(plist, { force: true });
    removed.push(plist);
  }
  return removed;
}

function parseArgs(argv) {
  const options = { uninstall: false, quit: false, dir: process.env.CAFFEINATE_APPLICATIONS_DIR || '', help: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--uninstall') options.uninstall = true;
    else if (arg === '--quit') options.quit = true;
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
  --quit        if Caffeinate is running, ask it to quit first (otherwise the install refuses)
  --uninstall   remove ${APP} and its start-at-login item; your rules and data are kept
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
      await ensureNotRunning({ quit: options.quit, appPaths: directories.map(dir => path.join(dir, APP)) });
      const removed = uninstall({ directories });
      console.log(removed.length ? removed.map(item => `Removed ${item}`).join('\n') : `${APP} is not installed.`);
      return;
    }
    if (process.platform !== 'darwin' || process.arch !== 'arm64') {
      throw new Error('caffeinate-install requires macOS and an arm64 Node.js runtime.');
    }
    const destination = await install(options.dir
      ? { packageDir: __dirname, applicationsDir: options.dir, quit: options.quit }
      : { packageDir: __dirname, applicationsDir: '/Applications', userApplicationsDir, quit: options.quit });
    console.log(`Installed ${destination}`);
  })().catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}

module.exports = { install, uninstall, parseArgs, readManifest, verifyStagedApp, ensureNotRunning, isRunningAt, defaultQuit, TEAM_ID };
