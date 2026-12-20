"""E842. One mixed batch, two independent seat policies, ordinary E638 games.

Use CPU Torch with CUDA hidden and frozen Bun on PATH from game/. Run --check
before training, --evaluate once both pairs verify, or omit flags for readback.
Only the challenger loader changes inside each isolated E673 evaluation process.
"""
import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from unittest.mock import patch

import torch


HERE = Path(__file__).resolve()
SIDES = ('corp', 'runner')
PROFILE = 'manual-compact-9-pass'


def member(fit, arm, side):
    return fit/(arm+'-'+side)/'0023.pt'


def manifest(arm, hashes, schema):
    # The panel fingerprints this file just like an ordinary checkpoint. Bind
    # the seat assignment and dispatcher as well as both verified weight files.
    return dict(arm=arm, schema=schema, specialists=hashes,
                adapter=sha256(HERE.read_bytes().replace(b'\r\n', b'\n')).hexdigest())


class Specialists(torch.nn.Module):
    """Split only after shared padding. The arena owns memory by game and seat."""

    def __init__(self, corp, runner):
        super().__init__()
        from model import state_width
        if (corp is runner or corp.spec != runner.spec or corp.spec.get('profile') != PROFILE
                or corp.config != runner.config or corp.device != runner.device
                or corp.device.type != 'cpu' or state_width(corp) != state_width(runner)):
            raise ValueError('Expected a compatible compact CPU policy for each seat')
        self.corp, self.runner = corp, runner
        self.device, self.spec, self.config = corp.device, corp.spec, corp.config
        self.width, self.state_width = corp.width, state_width(corp)
        self.eval()

    def forward(self, state, board, actions, hidden):
        if self.training or torch.is_grad_enabled():
            raise ValueError('Specialists are for evaluation only')
        side = state[:, 0]  # Acting seat, independent of whose turn it is.
        if not ((side == 0) | (side == 1)).all():
            raise ValueError('Unknown acting seat')
        scores = hidden.new_empty(actions.shape[:2])
        values = hidden.new_empty(len(state))
        memory = torch.empty_like(hidden)
        for i, policy in enumerate((self.corp, self.runner)):
            ix = torch.where(side == i)[0]
            if len(ix):
                selected = [x.index_select(0, ix) for x in (state, board, actions, hidden)]
                logits, value, _, next_hidden = policy(*selected, compute_belief=False)
                scores.index_copy_(0, ix, logits)
                values.index_copy_(0, ix, value)
                memory.index_copy_(0, ix, next_hidden)
        return scores, values, None, memory


def load_pair(path, spec, device, load):
    data = torch.load(path, weights_only=True, map_location='cpu')
    arm, hashes = data['arm'], data['specialists']
    if (arm not in ('a', 'b') or path.name != arm+'.pt' or set(hashes) != set(SIDES)
            or len(set(hashes.values())) != 2 or data != manifest(arm, hashes, data['schema'])):
        raise ValueError('Changed pair or specialist adapter')
    members = []
    for side in SIDES:
        raw = member(path.parent.parent, arm, side).read_bytes()
        if sha256(raw).hexdigest() != hashes[side]:
            raise ValueError('Changed specialist checkpoint')
        net, state = load(BytesIO(raw), spec, device)
        if (state['schema'] != data['schema'] or state['metadata']['teacher_free'] is not True
                or state['metadata']['specialist'] != side):
            raise ValueError('Expected the original Scratch profile')
        members.append(net)
    return Specialists(*members), state


def live_only(play):
    # A late cache miss must fail before replaying even one control game.
    def checked(settings, jobs, networks, *args, **kwargs):
        if (settings['pool'] != 'dev' or not isinstance(networks['net'], Specialists)
                or len(jobs) != 288 or any((j['corp'] == 'net') == (j['runner'] == 'net') for j in jobs)
                or any({j['index'] for j in jobs if j[s] == 'net'} != set(range(144)) for s in SIDES)):
            raise ValueError('Expected exactly one live game per deal and challenger seat')
        return play(settings, jobs, networks, *args, **kwargs)
    return checked


def worker(argv):
    # This interpreter starts in the frozen tree. Leave all its files, rules,
    # pilot sampling, full Past, controls and scorecard unchanged.
    sys.path.insert(0, str(Path('bench/neural').resolve()))
    import panel
    import train
    args = panel.arguments(argv)
    if (args.confirm or args.overlap_past or not args.compact or not args.control_cache
            or args.deals not in ('seat-e638-a-dev', 'seat-e638-b-dev')
            or args.deals != 'seat-e638-'+args.checkpoint.stem+'-dev'
            or torch.cuda.is_available() or Path.cwd().name != 'reference-e673'):
        raise ValueError('Expected a frozen E638 CPU development grid')
    load = train.load

    def paired(path, spec, device):
        if path == args.checkpoint:
            return load_pair(path, spec, device, load)
        if path != args.past:
            raise ValueError('Unexpected opponent')
        return load(path, spec, device)

    with patch.object(train, 'load', paired), patch.object(train, 'play', live_only(train.play)):
        return panel.run(args)


if __name__ == '__main__' and sys.argv[1:2] == ['--worker']:
    raise SystemExit(worker(sys.argv[2:]))


sys.path.insert(0, str(HERE.parent))
from actor_exchange import exclusive
import anchor_panels as archive
from dual_report import require
import exchange_panels as panels
from natural_panels import hard_reference
from runner_panels import compare


class Pair(archive.Point):
    def panel(self, arm):
        return self.checkpoint(arm).parent/(arm+'-graph')


def candidate(fit, learners, previous, *, publish=False):
    require(set(learners) == {'a', 'b'}, 'Expected both E842 origins')
    seen = {v for point in previous.values() for v in point.values()} | {panels.PAST_SHA}
    manifests = {}
    for arm in 'ab':
        require(set(learners[arm]) == set(SIDES), 'Missing specialist')
        hashes = {}
        for side in SIDES:
            checks = learners[arm][side]['checkpoints']
            require(len(checks) == 24, 'Wrong specialist age')
            path = member(fit, arm, side)
            require(checks[-1] not in seen and panels.training.digest(path) == checks[-1],
                    'Changed or repeated specialist')
            saved = torch.load(path, weights_only=True, map_location='cpu', mmap=True)
            spec = saved['schema']
            require(spec.get('profile') == PROFILE and spec['version'] == 2
                    and saved['metadata']['teacher_free'] is True and saved['metadata']['specialist'] == side,
                    'Wrong specialist profile or seat')
            if side == 'corp':
                schema = spec
            require(schema == spec, 'Different specialist inputs')
            seen.add(checks[-1])
            hashes[side] = checks[-1]
        manifests[arm] = manifest(arm, hashes, schema)

    paths = {a: fit/'panels'/(a+'.pt') for a in 'ab'}
    for arm, path in paths.items():
        if publish and not path.exists():
            path.parent.mkdir(exist_ok=True)
            with path.open('xb') as out:
                torch.save(manifests[arm], out)
        require(torch.load(path, weights_only=True, map_location='cpu') == manifests[arm],
                'Different seat assignment or adapter')
    return Pair('specialist', paths, {a: panels.training.digest(p) for a, p in paths.items()})


def evaluate(pair):
    original = panels.command

    def command(*args, **kwargs):
        cmd = original(*args, **kwargs)
        require(cmd[:3] == [sys.executable, '-IB', 'bench/neural/panel.py'], 'Changed frozen launcher')
        return [sys.executable, '-IB', str(HERE), '--worker', *cmd[3:]]

    with patch.object(panels, 'command', command):
        panels.evaluate(pair, grid=archive.Grid)


def report(*, check=False, play=False):
    require(not (check and play), 'Choose preflight or evaluation')
    points, rates, fields = archive.setup(anchor=False, launch=check or play)
    rows, times = {}, {}
    for name, point in points.items():
        rows[name], times[name] = archive.read(point, fields)
    result = dict(checkpoints={k: p.hashes for k, p in points.items()}, panel_s=times,
                  games_h=rates, grids={a: f['deals'] for a, f in fields.items()},
                  parent_to_control=compare(rows, 'parent', 'control'),
                  note='E638 development only. Intervals cluster rivals by opening and condition '
                       'on the fitted pairs. Step caps count as nonwins.')
    if check:
        return result

    from specialist_trial import ROOT
    import specialist_results
    run = specialist_results.report()
    inputs = ROOT/'fit', run['learners'], result['checkpoints']
    if play:
        with exclusive(ROOT/'panels.lock'):
            evaluate(candidate(*inputs, publish=True))
    pair = candidate(*inputs)
    rows['specialist'], times['specialist'] = archive.read(pair, fields)
    result['checkpoints']['specialist'] = pair.hashes
    result['members'] = {a: {s: r['checkpoints'][-1] for s, r in sides.items()}
                         for a, sides in run['learners'].items()}
    if 'games_h' in run:
        rates['specialist'] = run['games_h']
    return dict(result, control_to_specialist=compare(rows, 'control', 'specialist'),
                parent_to_specialist=compare(rows, 'parent', 'specialist'),
                specialist_vs_hard_control=hard_reference(rows['specialist']))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--evaluate', action='store_true')
    options = parser.parse_args()
    print(json.dumps(report(check=options.check, play=options.evaluate), allow_nan=False))
