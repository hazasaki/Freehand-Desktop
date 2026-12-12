"""Black-box tests: sandbox repo, real Git, controllable agent process."""
from concurrent.futures import ThreadPoolExecutor
import csv
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest

BIN = os.environ['TREE_BIN']
FAKE = '''#!/bin/bash
set -eu
[[ "$*" == '--json -p -' ]]
readarray -t lines
name=${lines[-1]}
if [[ "$PWD" == *-repair/tree ]]; then name=repair;fi
[[ ! -e user-draft && ! -e staged-file ]]
echo "$name" >&2
echo "{\\\"type\\\":\\\"result\\\",\\\"summary\\\":\\\"reply:$name\\\",\\\"usage\\\":{\\\"input_tokens\\\":50,\\\"output_tokens\\\":30}}"
touch "$SYNC/$name.started"
assigned=$(git branch --show-current)
case $name in
 a|b) for ((n=0;n<200;n++)); do
        [[ -e "$SYNC/a.started" && -e "$SYNC/b.started" ]] && break
        sleep 0.025
      done
      [[ -e "$SYNC/a.started" && -e "$SYNC/b.started" ]]
      sleep 0.1;;
 child) test -f a; test ! -e b;;
 waiting) for ((n=0;n<500;n++)); do [[ -e "$SYNC/release" ]] && break; sleep 0.02; done
          [[ -e "$SYNC/release" ]];;
 verifier) if [[ -z "${CHECK_MODE:-}" ]]; then test -f waiting;test -e "$SYNC/release";fi
           if [[ "${CHECK_MODE:-}" == missing ]]; then echo 'FAIL: required artifact missing';exit 0;fi
           if [[ "${CHECK_MODE:-}" == fix ]]; then CHECK_MODE=fail; if [[ -f feature && -f repair ]]; then CHECK_MODE=pass;fi;fi
           printf 'tests executed'  | "$BIN" verdict "${CHECK_MODE:-pass}"; exit 0;;
 conflict-*) echo "$name" > shared; git add shared;;
 listener) "$BIN" sleep 20; "$BIN" inbox | grep -q wake;;
 broken) exit 7;;
 dirty) touch unfinished; exit 0;;
 switched) git switch --detach -q; exit 0;;
 orphan) git checkout --orphan other; git commit --allow-empty -qm unrelated; git branch -f "$assigned" HEAD; git switch -q "$assigned"; exit 0;;
esac
printf '%s\\n' "$name" > "$name"
git add -- "$name"
git commit -qm "$name"
'''


class Scenarios(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name)
        self.repo = self.home / 'repo with spaces'
        self.repo.mkdir()
        self.plan = self.home / 'tasks'
        self.state = self.home / 'state'
        (self.home / 'bin').mkdir()
        fake = self.home / 'bin/freehand'
        fake.write_text(FAKE)
        fake.chmod(0o700)
        self.env = dict(PATH=f'{fake.parent}:/usr/bin:/bin', HOME=str(self.home),
                        XDG_STATE_HOME=str(self.state), SYNC=str(self.home),
                        GIT_CONFIG_NOSYSTEM='1', LC_ALL='C', BIN=BIN)
        self.git('init', '-qb', 'main')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 'test@example.invalid')
        self.git('commit', '--allow-empty', '-qm', 'base')
        (self.repo / 'user-draft').touch()
        (self.repo / 'staged-file').touch()
        self.git('add', 'staged-file')

    def git(self, *args):
        return subprocess.check_output(['git', *args], cwd=self.repo, env=self.env, text=True).strip()

    def task(self, name, prompt=None):
        path = self.plan / name
        path.mkdir(parents=True, exist_ok=True)
        (path / 'task.md').write_text(prompt if prompt is not None else path.name)

    def call(self, *args):
        return subprocess.run([BIN, *args, self.plan], text=True, capture_output=True,
                              cwd=self.repo, env=self.env, timeout=30)

    def slots(self):
        run, = (self.state / 'freehand-tree').iterdir()
        with (run / 'tasks.tsv').open() as f:
            return {r['task']: run / r['directory'] for r in csv.DictReader(f, delimiter='\t')}

    def test_parallel_and_commit_handoff(self):
        for name in ['a', 'a/child', 'b', 'c', 'd']:
            self.task(name)
        head, dirty = self.git('rev-parse', 'HEAD'), self.git('status', '--porcelain')
        out = self.call('run', '--jobs', '2')
        self.assertEqual(out.returncode, 0, out.stderr)
        active = peak = 0
        for line in out.stderr.splitlines():
            active += int(line.startswith('start ')) - int(line.startswith('done '))
            peak = max(active, peak)
        self.assertEqual((active, peak), (0, 2))
        slots = self.slots()
        for name, slot in slots.items():
            self.assertEqual((slot / 'reply.md').read_text().strip(), 'reply:' + Path(name).name)
            self.assertEqual((slot / 'stderr.log').read_text().strip(), Path(name).name)
            base = (slot / 'base').read_text().strip()
            self.assertEqual(base, self.git('-C', slot / 'tree', 'rev-parse', 'HEAD^'))
            expected = head if name != 'a/child' else self.git('-C', slots['a'] / 'tree', 'rev-parse', 'HEAD')
            self.assertEqual(base, expected)
        self.assertEqual((head, dirty, 'main'), (self.git('rev-parse', 'HEAD'), self.git('status', '--porcelain'), self.git('branch', '--show-current')))

    def test_failed_subtrees_only(self):
        for name in ['broken', 'broken/x', 'broken/x/y', 'dirty', 'dirty/z', 'ok', 'switched', 'orphan']:
            self.task(name)
        self.assertNotEqual(self.call('run').returncode, 0)
        slots = self.slots()
        for name, slot in slots.items():
            status = (slot / 'status').read_text()
            if '/' in name:
                self.assertTrue(status.startswith('blocked'), status)
                self.assertFalse((slot / 'tree').exists())
            else:
                self.assertTrue(status.startswith('done' if name == 'ok' else 'failed'), status)
        self.assertTrue((slots['dirty'] / 'tree/unfinished').exists())
        self.assertIn('7', (slots['broken'] / 'status').read_text())

    def test_mail_scope_and_concurrent_delivery(self):
        for name in ['one', 'two']:
            self.task(name)
        self.assertEqual(self.call('run').returncode, 0)
        slots = self.slots()
        def mail(sender, *args, text=None):
            return subprocess.run([BIN, *args], cwd=slots[sender] / 'tree',
                                  env=self.env, text=True, input=text, capture_output=True, timeout=5)
        with ThreadPoolExecutor(max_workers=10) as pool:
            sent = list(pool.map(lambda i: mail('one', 'send', 'two', text=f'msg-{i:02d}'), range(10)))
        self.assertTrue(all(r.returncode == 0 for r in sent))
        page1 = mail('two', 'inbox').stdout
        page2 = mail('two', 'inbox', '8').stdout
        self.assertEqual((page1.count('from one'), page2.count('from one')), (8, 2))
        for i in range(10):
            self.assertEqual((page1 + page2).count(f'msg-{i:02d}\n'), 1)
        self.assertNotEqual(mail('one', 'send', '../two', text='bad path').returncode, 0)
        for text in ['', 'x'*4097, 'bad\x1b']:
            self.assertNotEqual(mail('one', 'send', 'two', text=text).returncode, 0)
        self.assertEqual(self.call('run').returncode, 0)
        other, = [r for r in (self.state / 'freehand-tree').iterdir() if r != slots['two'].parent]
        new_tree, = other.glob('*-two/tree')
        other_mail = subprocess.run([BIN, 'inbox'], cwd=new_tree, env=self.env, capture_output=True)
        self.assertEqual((other_mail.returncode, other_mail.stdout), (0, b''))
        self.assertNotEqual(subprocess.run([BIN, 'peers'], cwd=self.repo, env=self.env,
                                           capture_output=True).returncode, 0)

    def test_live_panel_scope_broadcast_and_verifier(self):
        owner = self.home / 'session'
        owner.mkdir()
        self.env['FREEHAND_SESSION'] = str(owner)
        self.task('verifier')
        self.task('waiting', '<script>not HTML</script>\nwaiting')
        proc = subprocess.Popen([BIN,'run','--jobs','2',self.plan],cwd=self.repo,env=self.env,
                                text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        def until(f):
            for _ in range(300):
                if f(): return
                time.sleep(.02)
            self.fail('timed out waiting for live projection')
        try:
            until(lambda: (self.home/'waiting.started').exists())
            slots=self.slots()
            run=slots['waiting'].parent.name
            self.assertFalse((self.home/'verifier.started').exists())
            panel,=(p for p in owner.glob('swarm-*') if p.is_dir())
            def cmd(*args, text=None, env=None):
                return subprocess.run([BIN,*args],input=text,text=True,capture_output=True,timeout=5,
                                      env=env or self.env,cwd=slots['waiting']/'tree')
            self.assertNotEqual(cmd('post',run,'@all',text='not allowed',env=self.env|{'FREEHAND_SESSION':str(self.repo)}).returncode,0)
            self.assertEqual(cmd('post',run,'@freehand-waiting',text='Check boundary').returncode,0)
            self.assertIn('from @coordinator',cmd('inbox').stdout)
            self.assertEqual(cmd('send','@all',text='Checked <script>bad()</script>').returncode,0)
            self.assertEqual(cmd('send','@coordinator',text='Ready to review').returncode,0)
            self.assertIn('Ready to review',cmd('board',run).stdout)
            until(lambda:'Ready to review' in (panel/'board.html').read_text())
            self.assertIn('1 running', (panel/'board.html').read_text())
            self.assertIn('&lt;script&gt;bad()&lt;/script&gt;', (panel/'board.html').read_text())
            self.assertNotIn('<script>',(panel/'members.html').read_text())
            self.assertIn("http-equiv='refresh'",(panel/'members.html').read_text())
            self.assertNotIn("http-equiv='refresh'",(panel/'members-paused.html').read_text())
        finally:
            (self.home/'release').touch()
            out,err=proc.communicate(timeout=10)
        self.assertEqual(proc.returncode,0,err)
        self.assertIn(f'swarm-ui: {panel}/board.html',out)
        self.assertNotIn("http-equiv='refresh'",(panel/'board.html').read_text())
        self.assertIn('@freehand-verifier',(panel/'members.html').read_text())

    def test_conflict_blocks_verifier_and_preserves_head(self):
        for name in ['conflict-a','conflict-b','verifier']:self.task(name)
        before=self.git('rev-parse','HEAD')
        out=self.call('run')
        self.assertNotEqual(out.returncode,0)
        self.assertIn('integration blocked',out.stderr)
        self.assertFalse((self.home/'verifier.started').exists())
        self.assertEqual(self.git('rev-parse','HEAD'),before)
        self.assertFalse((self.repo/'shared').exists())

    def test_integration_verdict_and_stale(self):
        owner=self.home/'session';owner.mkdir();self.env['FREEHAND_SESSION']=str(owner)
        for t in ['feature','checks','verifier']:self.task(t)
        for mode in ('fail','missing','pass'):
            self.env['CHECK_MODE']=mode
            out=self.call('run');self.assertEqual(out.returncode==0,mode=='pass',out.stderr)
            run=Path(out.stdout.splitlines()[0][5:]);tree=next(run.glob('*-verifier/tree'))
            self.assertTrue((tree/'feature').exists() and (tree/'checks').exists())
            path=owner/f'swarm-run-{run.name}.json'; snap=json.loads(path.read_text())
            self.assertEqual(snap['verdict']['result'],'not_verified' if mode=='missing' else mode)
        snap['finished']=False;path.write_text(json.dumps(snap));path.with_suffix('.pulse').write_text('1')
        state=subprocess.check_output([BIN,'native-state'],input='{}',cwd=owner,text=True)
        self.assertTrue(json.loads(state)['swarm']['stale'])

    def test_smart_routing(self):
        self.configure(models=[dict(model='cheap',inputs=['text']),dict(model='vision',inputs=['image','text']),
            dict(model='studio',inputs=['text','audio','image','video'])])
        self.task('check','inspect `still.PNG`')
        self.assertIn(' / vision / ',self.call('plan').stderr)
        cfg=self.plan/'check/worker.json'
        cfg.write_text('{"inputs":["audio","video"]}')
        self.assertIn(' / studio / ',self.call('plan').stderr)
        self.native(task='check',route={'model':'cheap'})
        self.assertIn('no approved match',self.call('run').stderr)
        self.assertFalse(self.state.exists())

    def test_fan_in(self):
        for n in ['a','b','assemble']:self.task(n)
        (self.plan/'assemble/worker.json').write_text('{"after":["a","b"]}')
        cycle=self.plan/'b/worker.json';cycle.write_text('{"after":["assemble"]}')
        self.assertIn('cycle',self.call('run').stderr)
        cycle.unlink()
        out=self.call('run');self.assertEqual(out.returncode,0,out.stderr)
        tree=self.slots()['assemble']/'tree'
        for n in ['a','b','assemble']:self.assertTrue((tree/n).exists())

    def test_worker_routing_validation(self):
        self.task('api')
        cfg=self.plan/'api/worker.json'
        for bad in [{'model':'--help'}, {'effort':'super'}, {'token':'hidden'}, []]:
            cfg.write_text(json.dumps(bad))
            self.assertNotEqual(self.call('run').returncode,0)
            self.assertFalse(self.state.exists())
        cfg.unlink(); cfg.symlink_to(self.plan/'api/task.md')
        self.assertNotEqual(self.call('plan').returncode,0)
        self.assertFalse(self.state.exists())

    def test_incomplete_media_not_published(self):
        for ext, length in [('wav',10000),('wav',12),('mp4',16),('exe',16)]:
            bad=subprocess.run([BIN,'media-ingest',ext,str(length)],input=b'RIFF0000WAVE1234',cwd=self.home,env=self.env,capture_output=True,timeout=5)
            self.assertNotEqual(bad.returncode,0)
            self.assertEqual(list((self.home/'media').glob('*')),[])

    def test_preflight_no_side_effects(self):
        self.task('fine')
        self.assertEqual(self.call('plan').stdout, 'HEAD -> fine\n')
        for value in ['0', '17', 'abc']:
            self.assertNotEqual(self.call('run', '--jobs', value).returncode, 0)
        self.task('bad', ' ')
        self.assertNotEqual(self.call('run').returncode, 0)
        (self.plan / 'bad/task.md').unlink()
        (self.plan / 'bad/task.md').symlink_to(self.plan / 'fine/task.md')
        self.assertNotEqual(self.call('run').returncode, 0)
        self.assertFalse(self.state.exists())
        self.assertEqual(self.git('branch', '--list'), '* main')


    def configure(self, **policy):
        self.owner=self.home/'session';self.owner.mkdir()
        self.env['FREEHAND_SESSION']=str(self.owner)
        self.native(op='policy',policy=policy)

    def native(self,**packet):
        return subprocess.run([BIN,'native-route'],input=json.dumps(packet),cwd=self.owner,env=self.env,
                              check=True, capture_output=True,text=True,timeout=3)

    def active(self,task):
        self.task(task)
        proc=subprocess.Popen([BIN,'run',self.plan],cwd=self.repo,env=self.env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: (proc.kill(),proc.wait()) if proc.poll() is None else None)
        self.until(lambda:(self.home/(task+'.started')).exists())
        slot=self.slots()[task]
        return proc,slot,slot.parent.name

    def until(self, predicate):
        for _ in range(300):
            if predicate():return
            time.sleep(.02)
        self.fail('timed out waiting for worker')

    def test_pause_resume_stop_and_ownership(self):
        self.configure()
        p,slot,r=self.active('waiting')
        op=lambda name:self.native(run=r,task='waiting',op=name)
        self.assertNotEqual(subprocess.run([BIN,'control',r,'waiting','pause'],env=self.env|{'FREEHAND_SESSION':str(self.repo)},capture_output=True).returncode,0)
        self.assertNotEqual(subprocess.run([BIN,'retry',r],cwd=self.repo,env=self.env,capture_output=True).returncode,0)
        for action,expected in [('pause','paused'),('resume','running'),('pause','paused')]:
            op(action);self.until(lambda:(slot/'status').read_text().strip()==expected)
        op('stop');self.assertNotEqual(p.wait(5),0)
        self.assertIn('stopped by coordinator',(slot/'status').read_text())
        with self.assertRaises(subprocess.CalledProcessError):op('resume')

    def test_sleep_and_read_receipt(self):
        self.configure()
        p,slot,r=self.active('listener')
        self.until(lambda:(slot/'status').read_text().strip()=='sleeping')
        self.native(run=r,task='@all',op='post',body='broadcast')
        time.sleep(.3);self.assertIsNone(p.poll())
        self.native(run=r,task='listener',op='post',body='wake')
        self.assertEqual(p.wait(5),0)
        snap=json.loads((self.owner/f'swarm-run-{r}.json').read_text())
        self.assertTrue(snap['posts'][-1]['read'])
        self.assertEqual(snap['members'][0]['usage']['tokens'],80)

    def test_crash_recovery_reuses_only_committed_tasks(self):
        self.configure(slots=1)
        self.task('earlier');p,slot,r=self.active('waiting')
        old=self.slots();before=(old['earlier']/'status').read_text()
        p.kill();p.wait(4);(self.home/'release').touch()
        retry=subprocess.run([BIN,'retry',r],cwd=self.repo,env=self.env,capture_output=True,text=True,timeout=5)
        self.assertEqual(retry.returncode,0,retry.stderr)
        new=Path(retry.stdout.splitlines()[0][5:]);self.assertNotEqual(new,slot.parent)
        self.assertEqual((new/'000-earlier/status').read_text(),before)
        self.assertTrue((new/'000-earlier/reused').exists())
        self.assertTrue((new/'001-waiting/tree/waiting').exists())
        self.assertTrue((slot/'tree').is_dir())

    def test_timeout(self):
        self.configure(seconds=1);self.task('waiting')
        self.assertNotEqual(self.call('run').returncode,0)
        self.assertIn('time limit',(self.slots()['waiting']/'status').read_text())

    def test_session_caps_and_token_gate(self):
        self.configure(slots=1,tokens=75)
        for name in ['first','second']: self.task(name)
        self.assertNotEqual(self.call('run').returncode,0)
        self.assertIn('token budget',(self.slots()['second']/'status').read_text())
        with self.assertRaises(subprocess.CalledProcessError):self.native(op='policy',policy={'repairs':4})

    def test_bounded_repair(self):
        self.configure(repairs=1);self.task('feature');self.task('verifier')
        self.env['CHECK_MODE']='fail'
        out=self.call('run');self.assertEqual(out.stdout.count('run: '),2,out.stderr)
        self.assertNotEqual(out.returncode,0)
        self.env['CHECK_MODE']='fix'
        out=self.call('run');self.assertEqual(out.returncode,0,out.stderr)
        self.assertEqual(out.stdout.count('run: '),2)
        self.assertIn('verdict: "pass"',out.stderr)
        self.assertFalse((self.repo/'repair').exists())


if __name__ == '__main__':
    unittest.main()
