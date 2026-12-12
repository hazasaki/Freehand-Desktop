"""Test the installed workbench against an isolated real jj repository."""
import os, subprocess, tempfile
from pathlib import Path
from unittest.mock import patch
from freehand import workbench as wb

with tempfile.TemporaryDirectory() as tmp, patch.object(wb.session, 'trust', return_value=True):
    os.environ.update(HOME=tmp, JJ_USER='Test', JJ_EMAIL='test@example.invalid')
    repo=Path(tmp)/'project';repo.mkdir()
    def jj(*args):subprocess.run(['jj',*args],cwd=repo,check=True,capture_output=True)
    jj('git','init','--no-colocate')
    path=repo/'file';path.write_text('before\n');jj('status')
    operation=wb.jj_panel(repo,repo)['history'][0]['id']
    path.write_text('after\n');jj('status');path.write_text('not saved\n')
    data=wb.jj_panel(repo,repo,operation)
    assert '+before' in data['patch'] and '-after' in data['patch'],data
    req=dict(action='jj-recover',operation=operation,target=data['target'],confirm=True)
    for values in ({'operation':'@'}, {'target':'@'}, {'confirm':False}):
        try:wb.jj_action(repo,req|values)
        except wb.WorkbenchError:pass
        else:raise AssertionError(values)
    dest=Path(wb.jj_action(repo,req)['path'])
    assert (dest/'file').read_text()=='before\n' and path.read_text()=='not saved\n'
    print('JJ preview, recovery and rejection checks passed')
