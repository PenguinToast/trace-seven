"""E1393. Attribute a million games of Runner growth to three types of decision.

From operator game/ run turn_parts.py ORIGIN SHARD with CUDA hidden and
one BLAS thread. Use --pilot to check identical policies on a separate seed.
The bits select the later policy on the first voluntary main choice, later
main choices and other voluntary menus, respectively. Both policies always
observe the actual history of their own game, including forced rows.
"""
from argparse import ArgumentParser
from collections import Counter
from hashlib import sha256
from pathlib import Path
import sys

import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from checkpoint_window import regular, require
from span_window import _bind
import turn_blocks as blocks
import turn_switch as prior


ORIGINS, SHARDS, FIELD = blocks.ORIGINS, blocks.SHARDS, blocks.FIELD
WIDTH, offsets = blocks.WIDTH, blocks.offsets
OUTPUT = Path('.neural/turn-parts-e1393')
ARMS = tuple(format(i, '03b') for i in range(8))
PHASES = ('first', 'later', 'other', 'forced')
config = _bind(blocks.config, ARMS=ARMS)


def identity(origin, pilot=False):
    spec = blocks.identity(origin, pilot)
    spec['seed'] = ('parts-pilot-e1393-' if pilot else 'parts-dev-e1393-')+origin[0]
    # E1382 checks the reference, lineage, runtime and original worker.
    for name in ('turn_parts.py', 'turn_follow.py', 'turn_returns.py', 'span_window.py',
                 'fork_precision.py', 'checkpoint_window.py', 'peer_follow.py', 'relay_parents.py',
                 'stride_parents.py', 'traverse_parents.py'):
        spec['code'][name] = sha256(regular(HERE/name).read_bytes().replace(b'\r\n', b'\n')).hexdigest()
    return spec


class Game(prior.Game):
    def __init__(self, job, zero, seed):
        super().__init__(job, zero)
        require(job['arm'] in ARMS, 'Unknown phase mask')
        self.owners = tuple(map(int, job['arm'])) + (0,)
        self.phases = bytearray()
        self.route = sha256()

    def act(self, frame, moves, tv):
        phase = self.phase(frame)
        require(len(moves) == 2 and all(0 <= m < frame['count'] for m in moves), 'Invalid move')
        index = PHASES.index(phase)
        use = self.owners[index]
        choice = moves[use]
        self.phases.append(48+index)
        self.route.update(bytes([use]))
        self.tally[phase] += 1
        self.tally[phase+'_tv'] += tv
        self.tally[phase+'_different'] += int(moves[0] != moves[1])
        self.tally['late_rows'] += use
        self.trace.update(frame['row'].encode())
        self.trace.update(choice.to_bytes(4, 'little'))
        return choice

    def result(self):
        return dict(super().result(), phases=self.phases.decode('ascii'), route=self.route.hexdigest())


class Parts(prior.Switch):
    # Keep E1382's common draws, paired recurrent state and prefix checks.
    __init__ = _bind(blocks.Blocks.__init__, Game=Game)
    respond = torch.inference_mode()(_bind(prior.Switch.respond.__wrapped__, ARMS=ARMS))


play = _bind(prior.evaluate, Rollout=Parts)
check_common = _bind(prior.validate, ARMS=ARMS)


def validate(rows, cfg):
    n = check_common(rows, cfg)
    for row in rows:
        phases, arm = row['phases'], row['arm']
        tally = Counter(row['tally'])
        require(arm in ARMS and isinstance(phases, str) and set(phases) <= set('0123')
                and all(phases.count(str(i)) == tally[name] for i, name in enumerate(PHASES))
                and not tally['forced_different'], 'Changed phase coverage')
        expected = bytes(0 if k == '3' else int(arm[int(k)]) for k in phases)
        require(sum(expected) == tally['late_rows'] and sha256(expected).hexdigest() == row['route'],
                'Changed phase assignments')
    return n


checked = _bind(blocks.checked, config=config, validate=validate)
run = _bind(blocks.run, identity=identity, config=config, play=play, checked=checked,
            validate=validate, OUTPUT=OUTPUT)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('origin', choices=ORIGINS)
    cli.add_argument('shard', type=int, choices=range(SHARDS))
    cli.add_argument('--pilot', action='store_true')
    run(**vars(cli.parse_args()))
