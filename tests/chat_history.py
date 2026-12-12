"""Replay once, including the image slots of turns removed by rewind."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from freehand import control, export

with TemporaryDirectory() as tmp:
    folder = Path(tmp)
    (folder / 'log').mkdir()
    (folder / 'images').mkdir()
    for n in (1, 2, 3):
        (folder / 'images' / f'{n}.png').touch()
    events = [
        dict(kind='user', ts=1, text='first', images=1),
        dict(kind='assistant', ts=2, text='answer'),
        dict(kind='user', ts=3, text='discarded', images=1),
        dict(kind='rewind', users=1),
        dict(kind='user', ts=4, text='replacement', images=1),
        dict(kind='tool_call', tool='bash', args='{"command":"echo pending"}'),
    ]
    path = folder / 'log/journal.jsonl'
    path.write_text(''.join(json.dumps(ev) + '\n' for ev in events))
    with patch.object(export, 'journal', wraps=export.journal) as journal:
        history = control.history(folder)
        journal.assert_called_once_with(folder)
    assert [ev['kind'] for ev in export.timeline(folder)] == ['user', 'assistant', 'user', 'bash']
    assert [(ev['n'], ev['text'], ev['pictures']) for ev in history if ev['type'] == 'user'] == [
        (0, 'first', ['1.png']), (1, 'replacement', ['3.png'])]
    assert history[-1]['type'] == 'tool' and not history[-1]['done']
    with path.open('a') as f:
        f.write(json.dumps(dict(kind='tool_result', tool='bash', exit_code=0)) + '\n')
    assert control.history(folder)[-1]['done']
    print('PASS: single journal read, rewind, pictures and live tool completion')
