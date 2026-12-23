const { app, BrowserWindow, ipcMain, dialog } = require('electron');
const fs = require('node:fs'),
  path = require('node:path'),
  crypto = require('node:crypto');
const { spawn, execFile } = require('node:child_process');
const run = require('node:util').promisify(execFile);
const root = path.resolve(__dirname, '..'),
  cache = path.join(__dirname, 'cache');
const sample = path.join(root, 'art', 'hosepipe_hollow', 'Hosepipe Hollow.workshop');
const smoke = process.argv.includes('--smoke');
fs.mkdirSync(cache, { recursive: true });
let win,
  project,
  dirty = false,
  blender = process.env.BLENDER_EXE;
const allowed = new Set();
const extensions = ['blend', 'glb', 'gltf', 'mesh'];
function handle(name, fn) {
  ipcMain.handle(name, (_, ...args) => fn(...args));
}
async function pick(title, extensions, save = false, defaultPath = root) {
  const opts = { title, defaultPath, filters: [{ name: title, extensions }] };
  const d = await (save
    ? dialog.showSaveDialog(win, opts)
    : dialog.showOpenDialog(win, { ...opts, properties: ['openFile'] }));
  if (!d.canceled) return save ? d.filePath : d.filePaths[0];
}
async function findBlender() {
  if (blender) return blender;
  const dirs = [
    path.join(app.getPath('home'), 'Downloads'),
    path.join(process.env.ProgramFiles || 'C:/Program Files', 'Blender Foundation'),
  ];
  const paths = dirs.flatMap((d) =>
    fs.existsSync(d)
      ? fs
          .readdirSync(d)
          .filter((n) => /^blender[ -]\d/i.test(n))
          .sort()
          .reverse()
          .map((n) => path.join(d, n, 'blender.exe'))
      : [],
  );
  blender = paths.find((f) => fs.existsSync(f));
  if (!blender) {
    try {
      await run('blender', ['--version'], { windowsHide: true });
      blender = 'blender';
    } catch {
      blender = await pick('Locate Blender', ['exe']);
    }
  }
  if (!blender) throw Error('Choose Blender or set BLENDER_EXE.');
  return blender;
}
async function asset(file, force = false) {
  const ext = path.extname(file).slice(1).toLowerCase();
  if (!allowed.has(file) || !extensions.includes(ext)) throw Error('Choose a supported local asset.');
  const stat = await fs.promises.stat(file);
  let src = file,
    meta = { scale: ext === 'glb' ? 100 : 1 };
  if (ext === 'blend' || ext === 'gltf') {
    const script = path.join(__dirname, 'convert.py');
    const key = crypto
      .createHash('sha256')
      .update(JSON.stringify([file, stat.mtimeMs, stat.size, fs.statSync(script).mtimeMs]))
      .digest('hex');
    src = path.join(cache, key + '.glb');
    const metadata = path.join(cache, key + '.json');
    if (force || ext === 'gltf' || !fs.existsSync(src) || !fs.existsSync(metadata)) {
      const exe = await findBlender();
      const args = ['--background', '--factory-startup', '--disable-autoexec'];
      if (ext === 'blend') args.push(file);
      args.push('--python-exit-code', '1', '--python', script, '--', src);
      if (ext === 'gltf') args.push(file);
      try {
        await run(exe, args, { windowsHide: true, maxBuffer: 32 * 1024 * 1024, timeout: 240000 });
      } catch (e) {
        throw Error('Blender export failed. ' + (e.stderr || e.stdout || e.message).slice(-650));
      }
    }
    meta = JSON.parse(fs.readFileSync(metadata, 'utf8'));
  }
  return {
    file,
    ext,
    name: path.basename(file, path.extname(file)),
    ...meta,
    data: new Uint8Array(await fs.promises.readFile(src)),
  };
}
function confirm() {
  return (
    !dirty ||
    dialog.showMessageBoxSync(win, {
      type: 'question',
      message: 'Discard unsaved edits?',
      buttons: ['Keep editing', 'Discard'],
      cancelId: 0,
      defaultId: 0,
    }) === 1
  );
}
handle('open', async (action) => {
  if (!confirm()) return;
  const file =
    action === 'sample'
      ? sample
      : action === 'new'
        ? null
        : smoke
          ? path.join(cache, 'roundtrip.workshop')
          : await pick('Open project', ['workshop']);
  if (!file && action !== 'new') return;
  const doc = file
    ? JSON.parse(await fs.promises.readFile(file, 'utf8'))
    : { version: 1, name: 'Untitled', assets: [], blocks: [], markers: [] };
  if (doc.version !== 1 || !Array.isArray(doc.assets)) throw Error('Unsupported project');
  for (const a of doc.assets) {
    a.file = path.resolve(path.dirname(file), a.file);
    if (a.file.startsWith('\\\\') || !extensions.includes(path.extname(a.file).slice(1).toLowerCase()))
      throw Error('Unsupported asset path');
    allowed.add(a.file);
  }
  project = file;
  dirty = false;
  return doc;
});
handle('import', async () => {
  const file = await pick('Import model or scene', extensions);
  if (file) {
    allowed.add(file);
    return asset(file);
  }
});
handle('read', asset);
handle('dirty', (value) => {
  dirty = value;
});
handle('save', async (doc, as) => {
  const dest = smoke
    ? path.join(cache, 'roundtrip.workshop')
    : (!as && project) ||
      (await pick('Save project', ['workshop'], true, project || path.join(root, 'Untitled.workshop')));
  if (!dest) return;
  for (const a of doc.assets) a.file = path.relative(path.dirname(dest), a.file).replaceAll('\\', '/');
  await fs.promises.writeFile(dest + '.tmp', JSON.stringify(doc, null, 2));
  await fs.promises.rename(dest + '.tmp', dest);
  project = dest;
  dirty = false;
  return dest;
});
handle('publish', async (kind, bytes) => {
  const model = kind === 'mesh',
    play = kind === 'play';
  const ext = model ? 'mesh' : 'pbmap';
  const dest =
    smoke || play
      ? path.join(cache, 'preview.' + ext)
      : await pick(
          model ? 'Export engine mesh' : 'Export playable map',
          [ext],
          true,
          project ? project.replace(/\.workshop$/i, '.' + ext) : root,
        );
  if (!dest) return;
  await fs.promises.writeFile(dest, Buffer.from(bytes));
  if (play && !smoke) {
    const exe = path.join(
      root,
      'target',
      'quick',
      'plastic-battalion' + (process.platform === 'win32' ? '.exe' : ''),
    );
    if (!fs.existsSync(exe)) throw Error('Build the game with cargo build --profile quick first.');
    const game = spawn(exe, ['--map', dest, '--crowd', '0'], { cwd: root, detached: true, stdio: 'ignore' });
    game.unref();
  }
  return dest;
});
handle('bricks', async () => new Uint8Array(await fs.promises.readFile(path.join(root, 'assets/meshes/heap.mesh'))));
handle('ready', () => ({ smoke, navigation: process.argv.includes('--navigation') }));
handle('result', async (message) => {
  if (!smoke) return;
  const image = await win.webContents.capturePage();
  fs.writeFileSync(path.join(cache, 'editor.png'), image.toPNG());
  fs.writeFileSync(path.join(cache, 'smoke.json'), JSON.stringify(message, null, 2));
  app.exit(message.error ? 1 : 0);
});
app.whenReady().then(() => {
  win = new BrowserWindow({
    width: 1560,
    height: 970,
    minWidth: 1140,
    minHeight: 710,
    show: !smoke,
    backgroundColor: '#171a1e',
    autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      backgroundThrottling: false,
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
    },
  });
  win.removeMenu();
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', (e) => e.preventDefault());
  win.on('close', (e) => {
    if (!confirm()) e.preventDefault();
  });
  win.webContents.on('console-message', (_, level, message) => {
    if (smoke) console.log(message);
  });
  win.loadFile(path.join(__dirname, 'index.html'));
  if (smoke) setTimeout(() => app.exit(2), 100000).unref();
});
app.on('window-all-closed', () => app.quit());
