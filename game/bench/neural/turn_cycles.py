"""E1506. Count E1473's extra widening opportunities without changing any action.

Run turn_cycles.py from operator game/ under the E1503 CPU environment.
All indices count policy observations from zero and omit automatic passes.
"""
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_cycles import Diagnostic
import turn_discovery as study
from turn_discovery import ROOT, _bind, game, require, wide


LIMIT = 2400  # Observation cutoff in E1473, distinct from the engine step cap.
PINS = {
    'clean': 'f9e76ac8b0dcc9e58c45a1d0d0947f694487f3f999327fc7c56ddee640f2443c',
    'hold': '6072361c609fc0d07360dff4492746748958f8bfd5c1b782ac76c34444e78c6f',
}


class Observer:
    def __init__(self, tape):
        self.tape = tape
        self.monitor = Diagnostic(False)
        self.rows = [dict(deal=i, format=p['corp']['format'], steps=e['steps'], winner=e['winner'],
                          obs=0, voluntary=0, exact=0, extra=0, early=0, first=None, last=None,
                          kinds=Counter(), offered=Counter(), turns=Counter())
                     for i, (p, e) in enumerate(zip(tape['pairs'], tape['ends'], strict=True))]

    def dispatch(self, seats, rows, memory, *_):
        # Return only taped moves. The collector needs neither scores nor
        # memory updates to verify the full ordered pre-action hash.
        replies = []
        for seat, row in zip(seats, rows, strict=True):
            i, who = seat
            d = self.rows[i]
            t = d['obs']
            action = self.tape['choices'][i][t]
            b, m = map(int, row[:2])
            require(type(action) is int and 0 <= action < m, 'Illegal taped move')
            before = len(self.monitor.extra)
            exact = self.monitor.observe(seat, row)
            d['obs'] += 1
            d['voluntary'] += int(m > 1)
            d['exact'] += int(exact)
            if len(self.monitor.extra) > before:
                require(not exact and m > 1, 'Overlapping or forced opportunity')
                kinds = row[52+32*b:-b].reshape(m, 36)[:, 1]
                d['turns'][f'{who}/{int(row[6])}'] += 1
                d['kinds'][int(kinds[action])] += 1
                d['offered'][','.join(map(str, sorted(kinds)))] += 1
                d['extra'] += 1
                d['early'] += int(t < LIMIT)
                if d['first'] is None:
                    d['first'] = t
                d['last'] = t
            replies.append((action, 0., 0., memory[seat]))
        return replies

    def verify(self, ends, choices):
        require(ends == self.tape['ends'] and choices == self.tape['choices']
                and [list(v) for v in self.monitor.precise.summary()] == self.tape['visits']
                and sum(r['extra'] for r in self.rows) == len(self.monitor.extra)
                and all(d['obs'] == e['steps']-e['passes'] == len(a)
                        for d, e, a in zip(self.rows, ends, choices, strict=True)),
                'Changed terminal, ordered input digest, action tape or exact visit history')
        return self.rows


def summarize(rows):
    hits = [d for d in rows if d['extra']]
    totals = {k:sum(d[k] for d in rows) for k in ('steps','obs','voluntary','exact','extra','early')}
    peak = max((d['extra'] for d in hits), default=0)
    return dict(**totals, games=len(rows), flagged=len(hits), max_extra=peak,
                early_flagged=sum(d['early'] > 0 for d in hits),
                peak_share=peak/totals['extra'] if hits else None,
                obs_share=totals['extra']/totals['obs'] if rows else None,
                voluntary_share=totals['extra']/totals['voluntary'] if totals['voluntary'] else None)


def report(rows):
    return dict(total=summarize(rows), by_format={
        key:summarize([d for d in rows if d['format'] == key]) for key in sorted({d['format'] for d in rows})},
        through_cutoff=summarize([d for d in rows if d['obs'] <= LIMIT]),
        beyond_cutoff=summarize([d for d in rows if d['obs'] > LIMIT]),
        by_deal=[d['extra'] for d in rows], hits=[d for d in rows if d['extra']])


def replay(bun, root, path, net, arm, label, pairs):
    identity = study.session(bun, arm, label, pairs)
    doc = study.read(ROOT/arm/'0.json', identity)
    require(doc['digest'] == PINS[arm] and doc['tape']['pairs'] == pairs, 'Changed draw zero')
    observer = Observer(doc['tape'])
    collect = _bind(game.batch.collect.__wrapped__, dispatch=observer.dispatch)
    ids = {k:i for i,k in enumerate(net.spec['cardIds'], 1)}
    cmd = [*game.command(bun, root, 'expanded_round'), '--play', path]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        try:
            ends, choices, histories = collect(proc, pairs, ids, net, label=label)
            del histories
            proc.stdin.close()
            require(proc.wait(timeout=30) == 0 and not proc.stdout.read(), 'Replay failed')
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
    wide.field.current(root)
    require(study.session(bun, arm, label, pairs) == identity, 'Runtime changed during replay')
    return observer.verify(ends, choices)


def run():
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and not torch.cuda.is_available(), 'CPU only')
    torch.use_deterministic_algorithms(True)
    torch.set_num_threads(2)
    torch.manual_seed(1503)
    field, bun = wide.field, shutil.which('bun')
    with TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root, field.NEW) == field.EXPECTED[field.NEW], 'Different E1503 engine')
        net = study.restore(bun, root)
        label, pairs = study.schedule(bun, root, 0)
        path = Path(tmp)/'schedule.json'
        game.store(path, pairs)
        results = {arm:replay(bun, root, path, net, arm, label, pairs) for arm in PINS}
    rows = results['clean'] + results['hold']
    return dict(digests=PINS, arms={k:report(v) for k,v in results.items()}, total=summarize(rows),
                affected_pairs=len({d['deal'] for d in rows if d['extra']}), rows_digest=game.hash_json(rows))


if __name__ == '__main__':
    print(json.dumps(run(), sort_keys=True, allow_nan=False))
