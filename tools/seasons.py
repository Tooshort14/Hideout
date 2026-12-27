#!/usr/bin/env python3
"""Writes data/seasons.json: what things cost on each day of the seasons so far, for people who weren't there.

    tools/seasons.py <hideout.db>

Hideout collects these from tlicompanion.com while a season is on, and that site only has the season that's on. So this
has to be done with somebody's own file before a season ends. Seasons that aren't in that file are kept as they were.

One list for each item, from the season's first known day on. 0: nobody looked that day."""
import datetime, json, os, sqlite3, sys

FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), '../data/seasons.json')

seasons = json.load(open(FILE))['seasons'] if os.path.exists(FILE) else {}
found = {}
for season, item, date, price in sqlite3.connect(sys.argv[1]).execute('SELECT season, item, date, price FROM history'):
    found.setdefault(season, {}).setdefault(item, {})[date] = float(f'{price:.4g}')
for season, items in found.items():
    first = min(min(d) for d in items.values())
    seasons[str(season)] = {
        'first': (datetime.date(1970, 1, 1) + datetime.timedelta(days=first)).isoformat(),
        'items': {str(i): [d.get(n, 0) for n in range(first, max(d) + 1)] for i, d in sorted(items.items())},
    }

def number(p):
    return str(int(p)) if p == int(p) else repr(p)

with open(FILE, 'w') as f:
    f.write('{"from":"Prices: tlicompanion.com","seasons":{\n')
    f.write(',\n'.join('"%s":{"first":"%s","items":{\n%s\n}}' % (s, v['first'], ',\n'.join('"%s":[%s]' % (i, ','.join(map(number, p))) for i, p in v['items'].items())) for s, v in sorted(seasons.items(), key=lambda x: int(x[0]))))
    f.write('\n}}\n')
print({s: len(v['items']) for s, v in seasons.items()}, os.path.getsize(FILE), 'bytes')
