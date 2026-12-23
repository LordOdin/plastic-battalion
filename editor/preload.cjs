const { contextBridge, ipcRenderer } = require('electron');
const api = {};
for (const name of ['open', 'import', 'read', 'bricks', 'dirty', 'save', 'publish', 'ready', 'result'])
  api[name] = (...args) => ipcRenderer.invoke(name, ...args);
contextBridge.exposeInMainWorld('workshop', api);
