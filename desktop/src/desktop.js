// Only the main Freehand UI, never an embedded file, preview or external origin.
(() => {
  if (window.top !== window || location.origin !== HOST || location.pathname !== '/') return;
  localStorage.removeItem('freehandAuthToken');
  sessionStorage.setItem('freehandAuthToken', AUTH);
  let folder, command;
  window.onFreehandSession = id => command?.("session", id);
  window.freehandDesktop = Object.freeze({
    platform: 'win32',
    pickFolder: () => new Promise(resolve => {
      if (folder) return resolve(null);
      folder = resolve;
      window.ipc.postMessage('pickFolder');
    }),
    onCommand: listener => { command = listener; },
    notify: (_title, _body, session, options) => {
      window.ipc.postMessage(JSON.stringify({ session, done: options.ok }));
    },
    focus: () => window.ipc.postMessage('focus'),
    attention: () => window.ipc.postMessage('attention')
  });
  window.onFolderPicked = path => {
    const callback = folder;
    folder = undefined;
    callback?.(path);
  };
})();
