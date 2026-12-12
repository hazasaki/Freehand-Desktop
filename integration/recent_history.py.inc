    entries = export.timeline(d, events=events_with_pictures())
    if earlier is not None:
        entries = list(entries)
        if len(entries) > 120:
            turns = [i for i, e in enumerate(entries) if e['kind'] == 'user' and not e.get('queued')]
            if len(turns) > 3:
                # Keep at least three turns (including any live turn), and about 80 events.
                asked = min(len(turns) - 3, sum(i < len(entries) - 80 for i in turns))
                start = turns[asked]
                earlier.extend(e['text'] for e in entries[:start] if e['kind'] == 'user')
                entries = entries[start:]
    for e in entries:
