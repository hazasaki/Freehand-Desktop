"""Real Jujutsu, separate workspaces, no Git CLI available to the runner."""
import json, os, shutil, subprocess, tempfile, unittest
from pathlib import Path

BIN = os.environ['TREE_BIN']
WORKER = '''#!/bin/bash
set -eu
readarray -t lines
echo '{"type":"result","summary":"finished"}'
name=${lines[-1]}
[[ -d .jj && ! -e .git && ! -e draft && -f seed ]]
"$TREE_BIN" peers >/dev/null
case $name in
 a) echo message | "$TREE_BIN" send a/child;;
 child) test -f a; test ! -f b; "$TREE_BIN" inbox | grep -q message;;
 dirty) touch leftover;exit 0;;
 oversized) truncate -s 1100000 new; exit 0;;
 conflict-*) echo "$name" >seed;;
 broken) if [[ ! -e "$HOME/retry" ]];then exit 1;fi;;
 verifier) test -f child;test -f b;test -f a;printf 'all present' | "$TREE_BIN" verdict pass;exit 0;;
esac
touch "$name"
jj commit -m "$name"
'''

@unittest.skipUnless(shutil.which('jj'), 'requires jj')
class Jujutsu(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name)
        self.repo = self.home / 'jj repo'
        self.tasks = self.home / 'tasks'
        self.runs = self.home / '.local/state/freehand-tree'
        self.env = dict(HOME=tmp.name,PATH=f'{tmp.name}:/usr/bin:/bin',TREE_BIN=BIN,
                        FREEHAND_SESSION=tmp.name,JJ_USER='test',JJ_EMAIL='test@example.invalid')
        (self.home/'jj').symlink_to(shutil.which('jj'))
        for name,script in [('git','#!/bin/sh\ntouch "$HOME/git-used";exit 80\n'), ('freehand',WORKER)]:
            (self.home/name).write_text(script)
            (self.home/name).chmod(0o700)
        self.repo.mkdir()
        self.jj('git','init','--no-colocate')
        (self.repo/'seed').write_text('seed')
        self.jj('commit','-m','base')
        (self.repo/'draft').write_text('uncommitted')
        self.addCleanup(lambda:self.assertFalse((self.home/'git-used').exists()))

    def jj(self,*args):
        return subprocess.check_output(['jj',*args],cwd=self.repo,env=self.env,text=True,stderr=subprocess.PIPE).strip()

    def start(self,*tasks):
        for name in tasks:
            t=self.tasks/name
            t.mkdir(parents=True,exist_ok=True)
            (t/'task.md').write_text(t.name)
        return self.call('run',self.tasks)

    def call(self,*args):
        return subprocess.run([BIN,*args],env=self.env,cwd=self.repo,capture_output=True,text=True,timeout=30)

    def test_handoff_messages_and_merge(self):
        initial=self.jj('log','--no-graph','-r','@-','-T','commit_id')
        assert not (self.repo/'.git').exists()
        p=self.start('a','a/child','b','verifier')
        self.assertEqual(p.returncode,0,p.stderr)
        run,=self.runs.iterdir()
        self.assertEqual(json.loads((run/'003-verifier/verdict.json').read_text())['result'],'pass')
        self.assertEqual((self.repo/'draft').read_text(),'uncommitted')
        self.assertEqual(initial,self.jj('log','--no-graph','-r','@-','-T','commit_id'))
        self.assertFalse((self.repo/'child').exists())

    def test_join(self):
        folder=self.tasks/'assemble'; folder.mkdir(parents=True)
        (folder/'worker.json').write_text('{"after":["one","two"]}')
        p=self.start('one','two','assemble');self.assertEqual(p.returncode,0,p.stderr)
        tree,=self.runs.glob('*/*-assemble/tree')
        for n in ['one','two','assemble']:self.assertTrue((tree/n).exists())

    def test_conflicts_block_before_verifier(self):
        p=self.start('conflict-a','conflict-b','verifier')
        self.assertNotEqual(p.returncode,0)
        self.assertIn('blocked verifier: jj integration conflict',p.stderr)
        self.assertEqual((self.repo/'seed').read_text(),'seed')

    def test_uncommitted_and_unsnapshotted(self):
        p=self.start('dirty','oversized')
        self.assertNotEqual(p.returncode,0)
        self.assertIn('uncommitted work',p.stderr)
        self.assertIn('Refused to snapshot',p.stderr)

    def test_retry(self):
        self.assertNotEqual(self.start('ok','broken').returncode,0)
        run,=self.runs.iterdir()
        (self.home/'retry').touch()
        p=self.call('retry',run.name)
        self.assertEqual(p.returncode,0,p.stderr)
        self.assertNotIn('start   ok',p.stderr)
        self.assertIn('start   broken',p.stderr)

if __name__ == '__main__':unittest.main()
