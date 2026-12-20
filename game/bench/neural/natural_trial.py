"""E839. Keep E769 registrations and chance, replace selected initial states.

Run natural_trial.py --train a, then --train b using the E809 CUDA environment.
Run without flags to check the two sources on CPU. Resume into a new directory
with --resume CHECKPOINT --sha256 DIGEST --output FRESH. Keep the same arm.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from dual_report import digest, require
import e769_inputs as source
import encoder_matched
import native
import natural_assignment as assignment
from natural_branch import Branch, admit
from natural_stream import COUNT, ROOT, sources, read
from natural_prefix import GAMES, SPLIT


def openings(arm):
    records = sources(arm)
    raw = (ROOT/(arm+'.balanced.json')).read_bytes()
    require(digest(raw) == assignment.BALANCED[arm], 'Changed split positions')
    items = json.loads(raw)
    require(len(records) == len(items) == COUNT, 'Missing E838 rounds')
    for i, (item, record) in enumerate(zip(items, records, strict=True)):
        cuts = dict(item['cuts'])
        proof = item['evidence']
        require(item['source'] == record[-1] and len(cuts) == len(item['cuts']) == proof['continued']
                and set(cuts) <= assignment.candidates(i) and all(v >= SPLIT for v in cuts.values())
                and sum(cuts.values()) == sum(proof['burn_in'].values()), 'Wrong midgame assignment')
    return records, items


class Continuations(Branch):
    """Retain only the source moves strictly before the cutoff. Never sample from a source suffix."""
    def __init__(self, cuts, moves):
        self.cut = Counter(cuts)
        self.choices = [t[:self.cut[i]] for i, t in enumerate(moves)]
        require(all(SPLIT <= n < len(moves[i]) for i, n in cuts.items()), 'No fresh choice')
        self.before = Counter()
        self.streams = {(i, seat): [] for i in cuts for seat in native.SEATS}
        self.moves, self.roots = {}, {}
        self.ordinals = None
        self.indices = None

    def retry(self, ids):
        require(self.ordinals is None and ids and len(ids) == len(set(ids))
                and all(0 <= i < GAMES for i in ids), 'Unexpected reference repair')
        self.ordinals = tuple(ids)
        for i in ids:
            self.roots.pop(i, None)
            for seat in native.SEATS:
                key = i, seat
                self.before.pop(key, None)
                self.moves.pop(key, None)
                if key in self.streams:
                    self.streams[key].clear()

    def dispatch(self, batch, proposed, traces):
        if self.ordinals is not None:
            batch = [dict(item, i=self.ordinals[item['i']]) for item in batch]
            if self.indices is None:
                self.indices = dict(zip(self.ordinals, traces, strict=True))
            traces = self.indices
        for item in batch:
            i = item['i']
            if len(traces[i]) < self.cut[i]:
                self.streams[i, item['side']].append(item['row'])
        # Check the entire private history and first live menu against
        # E838's pinned signature after the independent TS audit.
        return super().dispatch(batch, proposed, traces)


class Curriculum:
    def __init__(self, arm):
        self.arm = arm
        self.records, self.items = openings(arm)
        self.branch = None
        # A new action stream for every seat, including ordinary starts.
        # No condition on the old endpoint, winner or length enters the draw.
        self.seed = 100000 + source.plan().seeds[arm]

    def play(self, settings, jobs, nets, *, simulator, **kwargs):
        if simulator.shadow:
            require(self.branch is None and simulator.retry is None and len(jobs) == GAMES, 'Overlapping rollout')
            self.update = i = int(simulator.workload.stem)
            record = self.records[i]
            require(simulator.spec == json.loads(record[0].read_bytes()), 'Different chance or registrations')
            moves, _ = read(record)
            self.branch = Continuations(dict(self.items[i]['cuts']), moves)
            del moves
        else:
            require(simulator.reference and self.branch is not None, 'Unscoped recovery')
            self.branch.retry(simulator.retry)
        # arena.play reads the CPU generator's initial seed once and builds
        # per-seat streams using global deal indices, including on TS repair.
        with patch.object(native, 'Driver', self.branch.driver()), torch.random.fork_rng(devices=[]):
            torch.random.default_generator.manual_seed(self.seed)
            results, live = native.play(settings, jobs, nets, simulator=simulator, **kwargs)
        if simulator.retry is not None:
            # arena returns subset-local trajectory IDs. The normal general
            # merge preserves those objects and only reindexes game results.
            for trajectory in live:
                trajectory.job = simulator.retry[trajectory.job]
        return results, live

    def accepted(self, i, trajectories, sim, checked):
        b = self.branch
        require(b is not None and self.update == i and checked['streamed']
                and len(checked['checked']) == GAMES
                and sorted(checked['replayed']) == sorted(b.ordinals or ()), 'Unverified continuation or retry')
        b.verify(sim.trace)
        evidence = self.items[i]['evidence']
        require(b.signature() == evidence['prefix_sha256']
                and sum(b.before.values()) == sum(evidence['burn_in'].values()), 'Changed private history')
        prepared = admit(b, checked['checked'], trajectories, prepared=True)
        summary = prepared[-1]['natural']
        summary.update(arm=self.arm, round=i, subgames=len(b.cut), excluded=sum(b.before.values()),
                       roots=evidence['prefix_sha256'], draw_seed=self.seed)
        require(sum(map(len, sim.trace)) == summary['excluded'] + summary['observations'],
                'Unaccounted moves')
        self.branch = None
        return prepared


def arguments(arm, output, resume=None, sha=None):
    argv = encoder_matched.command(source.ROOT, arm+'-graph', output, seeds=source.plan().seeds, iterations=COUNT)
    argv[argv.index('--exe')+1] = str(source.EXE)
    argv.remove('--overlap-credit')
    idx = argv.index('--checkpoint')
    require(bool(resume) == bool(sha), 'Need a trusted resume hash together with a checkpoint')
    if resume:
        argv[idx:idx+2] = ['--resume', str(resume), '--resume-sha256', sha]
    else:
        argv[idx+1] = str(source.PARENTS[arm])
    args = native.arguments(argv+['--carry-adam'])
    args.natural_starts = assignment.BALANCED[arm]
    return args


def train(arm, dest, resume, sha):
    output = dest or ROOT/'fit'/(arm+'-graph')
    require(not output.exists() and output.resolve().is_relative_to(ROOT.resolve()), 'Expected a fresh E838 folder')
    args = arguments(arm, output, resume, sha)
    curriculum = Curriculum(arm)
    if resume:
        require(digest(resume.read_bytes()) == sha, 'Unexpected restart')
        state = torch.load(resume, weights_only=True, map_location='cpu')['metadata']
        require(state['natural_starts'] == args.natural_starts
                and state['resume']['initial_sha256'] == source.HASHES[arm], 'Wrong source or arm')
    with device_lock():
        native.run(args, curriculum=curriculum)
    require(curriculum.branch is None and (output/f'{COUNT-1:04d}.pt').is_file(), 'Incomplete natural run')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--train', choices='ab')
    cli.add_argument('--resume', type=Path)
    cli.add_argument('--sha256')
    cli.add_argument('--output', type=Path)
    a = cli.parse_args()
    if a.train:
        train(a.train, a.output, a.resume, a.sha256)
    else:
        for arm in 'ab':
            args = arguments(arm, ROOT/'fit'/(arm+'-graph'))
            print(arm, args.seed, sum(len(r['cuts']) for r in Curriculum(arm).items), args.natural_starts)
