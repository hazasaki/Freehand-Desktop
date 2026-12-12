// Only the main Freehand UI, never an embedded file, preview or external origin.
(() => {
  if (window.top !== window || location.origin !== HOST || location.pathname !== '/') return;
  localStorage.removeItem('freehandAuthToken');
  sessionStorage.setItem('freehandAuthToken', AUTH);
  let folder, command;
  window.onFreehandSession = id => command?.("session", id);
  window.freehandDesktop = Object.freeze({
    platform: 'win32',
    petEnabled: () => localStorage.getItem('fh.pet') === 'on',
    togglePet() {
      const state = this.petEnabled() ? 'off' : 'on';
      localStorage.setItem('fh.pet', state);
      window.ipc.postMessage('pet:' + state);
    },
    autoUpdates: () => localStorage.getItem('fh.updates') === 'on',
    toggleUpdates() { localStorage.setItem('fh.updates', this.autoUpdates() ? 'off' : 'on'); },
    checkUpdates() {
      window.ipc.postMessage('checkUpdates');
      return {message: 'Checking GitHub for stable Desktop releases…'};
    },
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
  addEventListener('DOMContentLoaded', () => {
    const root = document.documentElement;
    const forced = matchMedia('(forced-colors: active)');
    const syncTheme = () => window.ipc.postMessage('theme:' + (forced.matches ? 'system' : getComputedStyle(root).colorScheme));
    forced.addEventListener('change', syncTheme);
    new MutationObserver(syncTheme).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change', syncTheme);
    syncTheme();
    if (window.freehandDesktop.petEnabled()) window.ipc.postMessage('pet:on');
    if (window.freehandDesktop.autoUpdates()) window.ipc.postMessage('autoUpdate');
  }, {once:true});
  window.onFolderPicked = path => {
    const callback = folder;
    folder = undefined;
    callback?.(path);
  };
})();
