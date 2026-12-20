"""E663. Reproduce E657 shared with only the actor delivery kernel changed.

Run delivery_training.py E657_DIR NEW --run under E657's GPU environment.
Omit --run for CPU-only verification. Count the games only once.
"""
import argparse
import json
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_forward
import encoder_overlap
import encoder_stretch as study
import local_delivery
import ordered_actor
from stream_fixture import require


class Actor:
    """Install the guarded route only around a packed rollout, never the learner."""

    def __init__(self, args, play):
        self.args = args
        self.play = play
        self.session = None
        self.teacher_free = torch.load(args.checkpoint or args.resume, map_location='cpu',
                                       weights_only=True)['metadata']['teacher_free']
        require(self.teacher_free is True and args.shared_encoder, 'Expected shared Scratch parent')
        self.proofs = []

    def __call__(self, settings, jobs, networks, *, graphs, simulator, **kwargs):
        if self.session is None:
            self.session = ordered_actor.attach(graphs, self.args, self.teacher_free)
        if simulator.shadow:
            self.primary = simulator
        require(graphs['net'] is self.session and kwargs['packed_rollout']
                and kwargs['sample'] and kwargs['record'], 'Unexpected actor')

        def forward(net, graph, games, *, optimized):
            require(optimized and net is self.session.net and graph is self.session and games == len(jobs),
                    'Changed packed actor')
            return self.session.actor(jobs)

        with patch.object(native_forward, 'Forward', forward), local_delivery.ordered():
            return self.play(settings, jobs, networks, graphs=graphs, simulator=simulator, **kwargs)

    def finish(self, resume):
        proof = self.session.finish(self.primary.trace, resume['audit']['replayed'])
        self.proofs.append(proof)
        self.primary = None


def account_frames(proof, audit, calls):
    """Every primary or recovery actor row was accepted once or discarded once."""
    accepted = sum(r['steps']-r['passes'] for r in audit['checked'])
    discarded, choices = proof['discarded']
    require(calls and calls[0]['games'] == len(audit['checked'])
            and sum(r['games'] for r in calls[1:]) == len(audit['replayed'])
            and sum(r['batches'] for r in calls) == sum(proof['frames'])
            and sum(r['neural_steps'] for r in calls) == accepted + discarded
            and 0 <= choices <= discarded and (audit['replayed'] or discarded == 0),
            'Actor row accounting failed')


def coverage(folder, rounds=study.ROUNDS, *, repairs=False):
    proofs = json.loads((folder/'delivery.json').read_bytes())
    log = study.training.records(folder)
    graphs = [r for r in log if 'replays' in r]
    batches = [r for r in log if 'iteration' in r]
    require(len(proofs) == rounds == len(graphs) == len(batches), 'Missing delivery records')
    before, counts = [0]*3, [0, 0, 0]
    arenas = [r['arena'] for r in log if 'arena' in r]
    cursor = 0
    for i, (p, g, batch) in enumerate(zip(proofs, graphs, batches, strict=True)):
        require(p['before'] == before and p['guard_s'] > 0 and not g['oom']
                and (repairs or p['discarded'] == [0, 0]) and p['ordered'][1] > 0, 'Unverified delivery or changed tape')
        before = [a+b for a, b in zip(before, p['frames'], strict=True)]
        require(before[0]+before[1] == g['replays'] and before[2] == g['dynamic'],
                'Wrong graph replay count')
        audit = json.loads((folder/f'{i:04d}.audit.json').read_bytes())
        checked = audit['checked']
        if repairs:
            start = cursor
            while cursor < len(arenas) and sum(r['batches'] for r in arenas[start:cursor]) < sum(p['frames']):
                cursor += 1
            account_frames(p, audit, arenas[start:cursor])
        require(sum(p[k][0] for k in ordered_actor.ROUTES) == sum(r['steps']-r['passes'] for r in checked)
                and sum(p[k][1] for k in ordered_actor.ROUTES) == batch['decisions'], 'Wrong actor coverage')
        for j, key in enumerate(ordered_actor.ROUTES):
            counts[j] += p[key][1]
    require(not repairs or cursor == len(arenas), 'Unassigned recovery calls')
    return dict(frames=before, decisions=counts, guard_s=sum(p['guard_s'] for p in proofs))


def verify(source, root):
    for path in (source, root):
        study.check_workloads(path)
    old, left = study.session(source, 'graph')
    new, right = study.session(root, 'graph')
    require(json.loads((root/'graph/clock.json').read_bytes())['delivery'] is True
            and 'delivery' not in json.loads((source/'graph/clock.json').read_bytes()), 'Wrong comparison')
    routes = {}
    for arm in 'ab':
        name = arm+'-graph'
        prior, current = [p/'graph'/name for p in (source, root)]
        a, b = [dict(r[arm][2]) for r in (left, right)]
        for rec in (a, b):
            rec.pop('workload')
        require(a == b, 'Different workload or optimizer settings')
        study.check_prefix(prior, current, study.ROUNDS, identical_updates=False)
        epochs = [[r['ppo'] for r in study.training.records(folder) if 'ppo' in r] for folder in (prior, current)]
        require(epochs[0] == epochs[1], 'Changed PPO metrics')
        for i in range(study.ROUNDS):
            encoder_overlap.same(*(torch.load(folder/f'{i:04d}.pt', weights_only=True, map_location='cpu')
                                   for folder in (prior, current)))
        routes[arm] = coverage(current)
    return dict(original=old, delivery=new, routes=routes, ratio=new['games_h']/old['games_h'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('root', type=Path)
    parser.add_argument('--run', action='store_true')
    args = parser.parse_args()
    if args.run:
        study.check_workloads(args.source)
        study.session(args.source, 'graph')
        args.root.mkdir()
        for arm in 'ab':
            (args.root/(arm+'.json')).write_bytes((args.source/(arm+'.json')).read_bytes())
        encoder_overlap.launch(args.root, args.root/'graph', tail_release=True, fresh='graph', delivery=True)
    print(json.dumps(verify(args.source, args.root), allow_nan=False))
