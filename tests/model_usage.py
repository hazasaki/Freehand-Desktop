"""Run with the patched FreeHand interpreter. No account or provider required."""
import json
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path
from freehand.workbench import model_usage_rows

with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    journal = root / 'log/journal.jsonl'
    journal.parent.mkdir()
    start = datetime(2026, 1, 5, 10, tzinfo=timezone.utc)
    session = dict(path=root, created=start.isoformat(), meta={'model_calls': 0})
    totals = dict(id='demo', service='test', plan=True, model='current', input=120,
                  output=2, cost=0.50, cost_known=False, updated=start.timestamp())

    def rows():
        return model_usage_rows(session, totals)

    def add(model, price, day=0):
        record = dict(kind='model_call', ts=(start + timedelta(days=day)).timestamp(),
                      request_model=model, model='different-response-id', input_tokens=60,
                      output_tokens=1, cost_usd=price)
        with journal.open('a') as out:
            out.write(json.dumps(record) + '\n')

    assert rows() == [dict(totals, legacy=True)]
    add('parent', 1, -1)  # copied history before fork
    add('prior', 0.5)
    assert [r['model'] for r in rows()] == ['prior']
    session['meta']['model_calls'] = 2
    add('current', None)  # newer than the saved summary
    before, current = rows()
    assert before['cost'] == 0.5 and before['cost_known']
    assert not current['cost_known'] and current['unpriced'] == 1 and not current['cost']
    assert current['model'] == 'current' and current['id'] == before['id']
    add('current', 0.25)
    add('current', None, 1)
    before, current, later = rows()
    assert current['calls'] == 2 and current['cost'] == 0.25 and not current['cost_known']
    assert current['input'] + current['output'] == 122 and later['calls'] == 1
    with journal.open('a') as out:
        out.write('{"kind":"model_call",')
    assert rows() == [before, current, later]
    session['meta']['model_calls'] = 100
    assert rows() == [dict(totals, legacy=True)]
    print('PASS: model switches, live increments, partial pricing, day split, fork and legacy fallback')
