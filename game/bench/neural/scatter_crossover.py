"""E769. Compare ordinary and captured actor input delivery during shared PPO.

From game/ use --run after staging both schedules. Omit it for CPU readback.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import continued_training as training
import ordered_actor
import scatter_session
from stream_fixture import require

BASE = Path('.neural/scatter-e769')
CONFIG = dict(dispatch=False, two_step=False, scatter_crossover=True)
ORDER = 'ABBABAAB'
BLOCK = 3
ROUNDS = len(ORDER)*BLOCK


def enabled(i, *, order=ORDER, block=BLOCK):
    require(0 <= i < len(order)*block, 'Unexpected scatter update')
    return order[i//block] == 'B'


class Crossover(scatter_session.Session):
    def __init__(self, *args, start=0, order=ORDER, block=BLOCK):
        super().__init__(*args)
        self.start = self.index = start
        self.order, self.block = order, block

    def selected(self):
        return enabled(self.index-self.start, order=self.order, block=self.block)

    def actor(self, jobs):
        actor = super().actor(jobs)
        if actor is self.primary:
            # Both modes zero the same private history at begin(). A limit
            # of zero sends every nonempty batch through OrderedForward.
            # Recovery gets a separate ordinary actor in either mode.
            actor.limit = 384 if self.selected() else 0
        return actor

    def finish(self, traces, replayed):
        proof = super().finish(traces, replayed)
        scatter = proof['scatter']
        scatter.update(index=self.index, limit=self.primary.limit)
        require(bool(scatter['calls']) == self.selected(), 'Wrong primary delivery')
        self.index += 1
        return proof


def attach(graphs, args, teacher_free):
    base = ordered_actor.attach(graphs, args, teacher_free)
    settings = {}
    if getattr(args, 'resume', None):
        if getattr(args, 'reference_kl', False):
            from reference_trial import crossover as settings_for
        else:
            from scatter_resume import settings_for
        settings = settings_for(args)
    graphs['net'] = Crossover(base.stock, base.fast, **settings)
    return graphs['net']


def lane(log, proofs, *, start=0, order=ORDER, block=BLOCK):
    rounds = len(order)*block
    primaries = [r['arena'] for r in log if 'arena' in r and r['arena']['games'] == 432]
    updates = [r for r in log if 'iteration' in r]
    timers = [r for r in log if 'total_s' in r]
    audits = [r for r in log if 'audit_s' in r]
    graphs = [r for r in log if 'replays' in r]
    passes = [r['ppo'] for r in log if 'ppo' in r]
    require(len(proofs) == rounds and len(passes) == 2*rounds, 'Incomplete training')
    rows = []
    captures = 0
    for i, (p, a, u, t, audit, g) in enumerate(zip(proofs, primaries, updates, timers, audits, graphs, strict=True)):
        active = enabled(i, order=order, block=block)
        require(u['iteration'] == start+i and u['teacher_free'] and u['games'] == audit['verified'] == 432
                and audit['streamed'] and not audit['disputed'] and len(t['epochs_s']) == 2
                and all(epoch['choices'] == u['decisions'] > 0 for epoch in passes[2*i:2*i+2]),
                'Unverified update or missing PPO choices')
        s = p['scatter']
        require(all(type(v) is int for v in s.values()) and s['index'] == start+i
                and s['limit'] == (384 if active else 0) and s['bytes'] == a['upload_bytes'] > 0
                and captures <= s['graphs'] <= g['graphs'] and not g['oom'], 'Wrong scatter receipt')
        if active:
            # Every eligible primary frame must be captured. The ordered
            # ledger also includes ordinary TypeScript recovery frames.
            repairs = sum(p['frames']) - a['batches']
            require(0 < s['calls'] <= a['batches'] and 0 < s['rows'] <= a['neural_steps']
                    and 0 < s['graphs'] <= captures+s['calls']
                    and 0 <= p['frames'][0]-s['calls'] <= repairs
                    and -p['discarded'][0] <= p['ordered'][0]-s['rows'] <= 384*repairs,
                    'Missing capture coverage')
        else:
            require(s['calls'] == s['rows'] == 0 and s['graphs'] == captures, 'Scatter in ordinary update')
        captures = s['graphs']
        rows.append(dict(voluntary=u['decisions'], repairs=len(audit['replayed']), audit_s=audit['audit_s'],
                         rollout_s=t['rollout_s'], stage_s=t['staging_s'], ppo_s=sum(t['epochs_s']),
                         arena_s=a['seconds'], calls=s['calls'], rows=s['rows'],
                         **{k: a[k] for k in ('batches', 'neural_steps', 'read_s', 'pack_s', 'inference_s',
                                              'sample_record_s', 'upload_bytes')}))
    return rows


def measure(events, logs, proofs, *, read_lane=lane, labels=('ordinary', 'scatter')):
    require(len(events) == len(logs) == len(proofs) == 2, 'Expected paired learners')
    lanes = []
    for slot, trace in enumerate(events):
        saves = [e for e in trace if e['event'] == 'saved']
        require([e['index'] for e in saves] == [2*i+slot for i in range(ROUNDS)], 'Wrong save order')
        stamps = [e['clock'] for e in saves]
        require(all(a < b for a, b in zip(stamps, stamps[1:])), 'Invalid save clock')
        lanes.append(read_lane(logs[slot], proofs[slot]))
    # Both learners switch together. Use only the second learner's save
    # clock for shared wall time. Drop the first update of every block,
    # including repeated blocks. Phase totals below sum both workers.
    blocks = []
    for first in range(0, ROUNDS, BLOCK):
        last = first+BLOCK-1
        rows = [r for worker in lanes for r in worker[first+1:last+1]]
        blocks.append(dict(actor=labels[int(enabled(first))], first=first+1, last=last,
                           games=432*len(rows), seconds=stamps[last]-stamps[first],
                           **{k: sum(r[k] for r in rows) for k in rows[0]}))
    result = dict(blocks=blocks)
    for kind in labels:
        group = [b for b in blocks if b['actor'] == kind]
        totals = {k: sum(b[k] for b in group) for k in group[0] if k not in ('actor', 'first', 'last')}
        result[kind] = dict(totals, games_h=totals['games']*3600/totals['seconds'],
                            decisions_s=totals['voluntary']/totals['seconds'])
    return result


def report():
    total, _ = training.report(BASE, CONFIG)
    folders = [BASE/'graph'/(arm+'-graph') for arm in 'ab']
    total['scatter'] = measure([r['events'] for r in total['timeline']['runs']],
                               [training.records(f) for f in folders],
                               [json.loads((f/'delivery.json').read_bytes()) for f in folders])
    return total


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', action='store_true')
    if parser.parse_args().run:
        training.train(BASE, CONFIG)
    print(json.dumps(report(), allow_nan=False))
