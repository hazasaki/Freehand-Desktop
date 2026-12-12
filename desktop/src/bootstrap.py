"""Use the installed Freehand launcher; only the parent process reads stdout."""
import json, os, sys, fcntl, http.client
from pathlib import Path
from urllib.parse import urlsplit
from freehand import daemon

home = Path.home()
(home / '.freehand').mkdir(mode=0o700, exist_ok=True)
os.environ['PATH'] = ':'.join([str(Path(sys.executable).parent.resolve()), str(home / '.cargo/bin'), str(home / '.local/bin'),
    str(home / '.freehand/bin'), os.environ['PATH']])
for key in ('FREEHAND_SESSION', 'FREEHAND_TREE_RUN', 'FREEHAND_TREE_TASK'):
    os.environ.pop(key, None)
with (home / '.freehand' / 'desktop.lock').open('a') as guard:
    fcntl.flock(guard, fcntl.LOCK_EX)
    info = daemon.ensure(home)
    state = daemon.read_state()
    url = urlsplit(info['url'])
    if not state or state['url'] != info['url'] or url.scheme != 'http' or url.hostname != '127.0.0.1' or not url.port:
        raise RuntimeError('Invalid local Freehand address')
    def has(path, *markers):
        conn = http.client.HTTPConnection('127.0.0.1', url.port, timeout=5)
        try:
            conn.request('GET', path)
            res = conn.getresponse()
            text = res.read(2000000)
            return res.status == 200 and all(m in text for m in markers)
        finally:
            conn.close()
    if not (has('/', b'/swarm.js', b'/studio.js', b'/media.js', b'/workbench.js', b'/panels.js')
            and has('/swarm.js', b'swarm-controls-v6') and has('/media.js', b'uploadMedia')):
        print(json.dumps({'error': 'busy' if info['stale'] else 'upgrade'}))
    else:
        print(json.dumps({'port':url.port,'token':state['token']}))
