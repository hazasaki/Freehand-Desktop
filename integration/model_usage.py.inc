# Detailed usage only: Activity cards must still have one row per conversation.
from functools import lru_cache
from datetime import datetime
import math


@lru_cache(maxsize=512)
def _usage_groups(path, version, created):
    # Cache only counters, not journal text. A fork inherits its parent's journal.
    try:
        start = datetime.fromisoformat(created).timestamp()
    except (TypeError, ValueError, OverflowError, OSError):
        start = 0
    groups = {}
    calls = 0
    with path.open('rb') as stream:
        for line in stream:
            if b'"model_call"' not in line:
                continue
            try:
                e = json.loads(line)
                if not isinstance(e, dict) or e.get('kind') != 'model_call':
                    continue
                ts = float(e['ts'])
                day = time.localtime(ts)[:3]
                model = e.get('request_model') or e.get('model')
                if not isinstance(model, str) or not model:
                    continue
                inp, out = int(e['input_tokens']), int(e['output_tokens'])
                price = e.get('cost_usd')
                if price is not None and (not isinstance(price, (float, int)) or not math.isfinite(price)):
                    price = None
            except (ValueError, OverflowError, TypeError, KeyError, OSError):
                continue
            calls += 1
            if ts < start:
                continue
            group = groups.setdefault((day, model), dict(model=model, updated=ts, input=0,
                output=0, calls=0, unpriced=0, cost=0.0, cost_known=True))
            group['updated'] = max(ts, group['updated'])
            group['input'] += inp
            group['output'] += out
            group['calls'] += 1
            if price is None:
                group['unpriced'] += 1
                group['cost_known'] = False
            else:
                group['cost'] += price
    return calls, list(groups.values())


def model_usage_rows(s, row):
    path = s['path'] / 'log' / 'journal.jsonl'
    try:
        st = path.stat()
        calls, groups = _usage_groups(path, (st.st_ino, st.st_mtime_ns, st.st_size), s.get('created'))
    except OSError:
        calls, groups = 0, []
    # Older installs may have session totals only. Never add both totals and calls.
    if not calls or calls < (s.get('meta') or {}).get('model_calls', 0):
        return [dict(row, legacy=True)] if row.get('input') or row.get('output') or row.get('cost') else []
    return [dict(g, id=row['id'], service=row['service'], plan=row['plan']) for g in groups]
