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

    # Keep all prompt navigation, original turn numbers and queued messages,
    # without reading the command outputs of turns outside the latest page.
    events = []
    for n in range(20):
        events.append(dict(kind='user', ts=n, text=f'Question {n}'))
        events.append(dict(kind='user', ts=n + .1, text='queued', queued=True))
        for _ in range(14):
            events.extend([dict(kind='tool_call', tool='bash', args='{"command":"echo hi"}'),
                           dict(kind='tool_result', tool='bash', exit_code=0)])
        events.append(dict(kind='assistant', text='Reply 🐾'))
    events.extend([dict(kind='rewind', users=19), dict(kind='user', text='new question'),
                   dict(kind='tool_call', tool='bash', args='{}')])
    path.write_text(''.join(json.dumps(ev, ensure_ascii=False) + '\n' for ev in events))
    earlier = []
    with patch.object(export, 'bash_output', wraps=export.bash_output) as outputs, \
            patch.object(export, '_known_calls', side_effect=AssertionError('modern journal')):
        recent = control.history(folder, earlier=earlier)
    full = control.history(folder)
    assert recent == full[-len(recent):] and recent[-1]['done'] is False
    assert 0 < recent[0]['n'] < 19 and recent[-2]['n'] == 19
    assert outputs.call_count == sum(ev['type'] == 'tool' and ev['done'] for ev in recent)
    assert earlier == [ev['text'] for ev in full[:-len(recent)] if ev['type'] == 'user']

    # Older journal formats restore truncated messages from the transcript.
    reply = 'x' * 4001
    args = json.dumps({'command': 'y' * 3500})
    (folder / 'transcript.json').write_text(json.dumps({'items': [
        {'role': 'assistant', 'content': [{'text': reply}]}, {'arguments': args}]}))
    path.write_text(json.dumps(dict(kind='assistant', text=reply[:4000])) + '\n' +
                    json.dumps(dict(kind='tool_call', tool='bash', args=args[:3000])))
    messages = control.history(folder, earlier=[])
    assert messages[0]['text'] == reply and messages[1]['args'] == json.loads(args)
    print('PASS: recent page, queued prompts, output reads, Unicode and legacy transcripts')
