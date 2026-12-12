"""Two real Freehand sessions; simulated model on loopback, no user config or keys."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import subprocess
import shlex
import shutil
import sys
import tempfile
import threading

notes = {'api': 'The API uses user_id for the café account.', 'test': 'I’ll check for an empty user_id.'}
binary = Path(sys.argv[1]).resolve()
barrier = threading.Barrier(2, timeout=10)


class Model(BaseHTTPRequestHandler):
    def do_POST(self):
        try:
            self.reply()
        except (AssertionError, threading.BrokenBarrierError) as exc:
            print(f"mock protocol failed: {exc}", file=sys.stderr)
            self.send_error(400, "unexpected smoke-test request")

    def reply(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        assert self.path == '/v1/chat/completions'
        name, = (n for n in ('api', 'test') if f'marker-{n}' in str(body['messages']))
        peer = 'test' if name == 'api' else 'api'
        assert 'Coordinate parallel Freehand agents' in str(body['messages']), 'skill not advertised'
        assert body['model'] == 'local-' + name, body['model']
        results = [m['content'] for m in body['messages'] if m['role'] == 'tool']
        tool = shlex.quote(str(binary))
        if not results:
            barrier.wait()  # Both native sessions must have reached the provider.
            cmd = f"{tool} peers && printf '%s\\n' '{notes[name]}' | {tool} send {peer}"
        elif len(results) == 1:
            assert f'queued {peer} #1' in results[0], results[0]
            barrier.wait()  # Both messages have been published before either inbox is read.
            cmd = f'{tool} inbox'
        else:
            assert len(results) == 2 and f'#1 from {peer}\n{notes[peer]}' in results[-1], results
            cmd = None
        message = {'role': 'assistant', 'content': 'local-reply-' + name}
        if cmd:
            args = json.dumps({'command': cmd, 'description': 'Check swarm messages'})
            message.update(content=None, tool_calls=[{'type': 'function', 'id': f'call_{len(results)}',
                'function': {'name': 'bash', 'arguments': args}}])
        key = 'delta' if body['stream'] else 'message'
        if body['stream'] and cmd:
            message['tool_calls'][0]['index'] = 0
        payload = json.dumps({'choices': [{'index': 0, key: message,
                             'finish_reason': 'tool_calls' if cmd else 'stop'}]})
        mime = 'application/json'
        if body['stream']:
            payload = 'data: ' + payload + '\n\ndata: [DONE]\n\n'
            mime = 'text/event-stream'
        self.send_response(200)
        self.send_header('Content-Type', mime)
        self.end_headers()
        self.wfile.write(payload.encode())

    def log_message(self, *_):
        pass


with tempfile.TemporaryDirectory() as tmp, ThreadingHTTPServer(('127.0.0.1', 0), Model) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    root = Path(tmp)
    home, repo, plan = root / 'fh', root / 'Freehand Swarm · Demo', root / 'plan'
    home.mkdir(mode=0o700)
    shutil.copytree(Path(__file__).resolve().parents[1] / 'skills/swarm', home / 'skills/swarm')
    repo.mkdir()
    env = dict(HOME=tmp, FREEHAND_HOME=str(home), PATH=os.environ['PATH'],
               XDG_STATE_HOME=tmp, GIT_CONFIG_NOSYSTEM='1', LC_ALL='C.UTF-8')
    (home / 'config.json').write_text(json.dumps(dict(provider='openai-chat', model='test-model',
        api_base=f'http://127.0.0.1:{server.server_port}/v1', auth='none')))
    if os.environ.get('TEST_JJ'):
        env.update(JJ_USER='Test', JJ_EMAIL='test@example.invalid')
        subprocess.run(['jj','git','init','--no-colocate'],cwd=repo,env=env,check=True)
    else:
        subprocess.run(['git', 'init', '-q'], cwd=repo, env=env, check=True)
        subprocess.run(['git', '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid',
                        'commit', '--allow-empty', '-qm', 'base'], cwd=repo, env=env, check=True)
    for name in ('api', 'test'):
        (plan / name).mkdir(parents=True)
        (plan / name / 'task.md').write_text('Read-only task: marker-' + name)
    owner = root / 'coordinator-session'
    owner.mkdir()
    env['FREEHAND_SESSION'] = str(owner)
    (plan/'api/worker.json').write_text(json.dumps({'inputs':['audio','video'],'effort':'low'}))
    policy={'models':[{'model':'local-test','inputs':['text']},
                      {'model':'local-api','inputs':['text','audio','video']}]}
    subprocess.run([binary,'native-route'],cwd=owner,input=json.dumps({'op':'policy','policy':policy}),text=True,check=True)
    # Same Rust command used by the web host; per-session override wins over file.
    (plan/'test/worker.json').write_text(json.dumps({'model':'not-selected','effort':'low'}))
    subprocess.run([binary, 'native-route'], cwd=owner, input=json.dumps({'task':'test','route':{'model':'local-test','effort':'high'}}),text=True,check=True)
    cmd = subprocess.run([binary, 'run', plan], cwd=repo, env=env, timeout=35)
    if cmd.returncode:
        for log in root.glob('freehand-tree/*/*/activity.log'):
            print(log.read_text()[-2000:], file=sys.stderr)
        sys.exit(cmd.returncode)
    slots = list(root.glob('freehand-tree/*/*/tree'))
    sessions = [json.loads(p.read_text()) for p in home.glob('sessions/*/session.json')]
    snap=json.loads(next(owner.glob('swarm-run-*.json')).read_text())
    assert all(m['usage']['model']=='local-'+m['task'] for m in snap['members']),snap['members']
    assert all(p['read'] for p in snap['posts'] if p['kind']=='message')
    assert len(sessions) == len(slots) == 2
    assert {s['cwd'] for s in sessions} == {str(p) for p in slots}
    for tree in slots:
        name = tree.parent.name.split('-', 1)[1]
        assert (tree.parent / 'reply.md').read_text().strip() == 'local-reply-' + name
    for p in home.glob('sessions/*/config.json'):
        cfg=json.loads(p.read_text());name=Path(cfg['workdir']).parent.name.split('-',1)[1]
        assert (cfg['model'],cfg['reasoning_effort'])==('local-'+name,'low' if name=='api' else 'high'), (cfg['model'],cfg['reasoning_effort'])
    panel, = (p for p in owner.glob('swarm-*') if p.is_dir())
    assert all(s in (panel / 'board.html').read_text() for s in notes.values())
    assert '@freehand-test' in (panel / 'members.html').read_text()
    if len(sys.argv) == 3:
        shutil.copytree(panel, sys.argv[2])
        shutil.copy(next(owner.glob('swarm-run-*.json')),sys.argv[2])
    print('OK: two concurrent Freehand sessions, discovered skill, separate cwd and two-way mailbox exchange.')
