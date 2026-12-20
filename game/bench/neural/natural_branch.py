"""E828. One mixed natural-prefix PPO pilot, paired to the same fresh deal stream.

From game/ run natural_branch.py --run with the E809 CUDA environment.
Use --resume after an interruption between arms, or omit flags for CPU readback.
The two arms have identical fresh weights. Historical actions can reconstruct
only the prescribed burn-in. Suffix actions, outcomes and training credit
all come from the current self-play actors. Never use these as full-game
strength results. The assigned treatment is a different state distribution.
"""
import argparse
from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from dual_report import require
from resident import Resident
import encoder_live
from model import Policy
import native
import natural_prefix as prefix


FLAGS = ('--forced-passes --current-links --captions --resident --catalogue-padding '
         '--queued-ppo --ppo-no-prefill --bf16 --cuda-graphs --compact-graphs '
         '--packed-rollout --pinned-readback').split()
ROOTS = 'e0b354f13257b03944a5ed9cd4f092c9a8ac1df6ad868b526916659943456119'


ROOT = Path('.neural/natural-e828')
SEED = 1301
ARM = 'a'


class Branch:
    """Simulator-only history cursor. Never exposed to the model."""

    def __init__(self, streams, choices):
        self.streams = streams
        self.choices = choices
        self.cut = Counter()
        self.before = Counter()
        self.moves, self.roots = {}, {}
        for (deal, seat), rows in streams.items():
            require(seat in native.SEATS and 0 <= deal < len(choices), 'Wrong prefix seat')
            self.cut[deal] += len(rows)
        require(all(0 < k < len(choices[i]) for i, k in self.cut.items()), 'Missing continuation')

    def dispatch(self, batch, proposed, traces):
        actual = []
        for item, move in zip(batch, proposed, strict=True):
            i, side = key = item['i'], item['side']
            pos = len(traces[i])
            if pos < self.cut[i]:
                k = self.before[key]
                history = self.streams.get(key, ())
                require(k < len(history) and history[k] == item['row'], 'Changed prefix observation')
                self.before[key] += 1
                actual.append(self.choices[i][pos])
            else:
                if pos == self.cut[i] and pos:
                    require(native.COMPACT.unpack_from(item['row'])[1] > 1, 'Unexpected singleton root')
                    self.roots[i] = sha256(item['row']).hexdigest()
                self.moves.setdefault(key, []).append(move)
                actual.append(move)
        return actual

    def driver(self):
        branch = self

        class Driver(native.Driver):
            def receive(self, w):
                response = super().receive(w)
                self.batch = response['batch']
                return response

            def send(self, w, answers):
                # Arena draws for every row, including singletons. Replace
                # only the simulator dispatch for an archived prefix. The
                # trajectory's sampled prefix rows are discarded wholesale.
                actual = branch.dispatch(self.batch, answers, self.trace)
                self.batch = None
                super().send(w, actual)

        return Driver

    def signature(self):
        require(set(self.roots) == set(self.cut), 'Incomplete roots')
        stamp = sha256()
        for i in sorted(self.roots):
            prefix.stamp_root(stamp, i, self.roots[i], [self.streams[i, side] for side in native.SEATS])
        return stamp.hexdigest()

    def verify(self, traces):
        require(all(len(rows) == self.before[key] for key, rows in self.streams.items())
                and len(traces) == len(self.choices), 'Missing burn-in')
        for i, trace in enumerate(traces):
            n = self.cut[i]
            require(trace[:n] == self.choices[i][:n] and
                    sum(len(self.moves.get((i, side), ())) for side in native.SEATS) == len(trace)-n > 0,
                    'Incomplete mixed transcript')


def admit(branch, checked, trajectories, *, prepared=False):
    """Use only post-cut histories. No fictitious target for a seat that never acts."""
    seen = set()
    sequences, seats = [], Counter()
    counts = Counter()
    digest = sha256()
    for t in trajectories:
        require(t and 0 <= t.job < len(checked), 'Unknown game')
        i, seat = t.job, int(t[0][0][4])
        require(seat in (0, 1) and all(item[0][4] == seat for item in t), 'Seat changed')
        key = i, native.SEATS[seat]
        require(key not in seen and checked[i]['deal'] == i and checked[i]['winner'] in native.SEATS,
                'Missing referee result or repeated seat')
        seen.add(key)
        skip = branch.before[key]
        moves = branch.moves.get(key, [])
        require(len(t) == skip+len(moves), 'Missing prefix or suffix')
        if not moves:
            continue
        suffix = t[skip:]
        z = 1 if checked[i]['winner'] == key[1] else -1
        rows = [item[0] for item in suffix]
        require([int(row[2]) for row in rows] == moves and all(row[3] == 0 for row in rows[:-1])
                and int(rows[-1][3]) == z, 'Changed live moves or outcome')
        seq = native.Sequence(rows, z, [item[1:4] for item in suffix])
        native.credit(seq, .8, .95)
        sequences.append(seq)
        for row in rows:
            digest.update(row)
            if row[1] > 1:
                seats[key[1]] += 1
                counts[i] += 1
    needed = {key for key, records in branch.moves.items() if records}
    require(needed <= seen and {k for k, n in branch.before.items() if n} <= seen
            and set(counts) == set(range(len(checked))), 'Dropped live or historical seat')
    behavior = native._hash_behavior(sequences, {})
    metrics = dict(observations=sum(len(s.rows) for s in sequences),
                           choices=sum(seats.values()), by_seat=dict(seats),
                           only_one_active_seat=2*len(checked)-len(sequences),
                           continued_choices=sum(counts[i] for i in branch.cut),
                           rollout=digest.hexdigest(), behavior=behavior.hexdigest())
    if prepared:
        return sequences, [], digest, behavior, metrics['choices'], dict(natural=metrics)
    return sequences, metrics


def evidence_hash(audit, actions):
    body = json.dumps([audit, actions], sort_keys=True, separators=(',', ':'), allow_nan=False)
    return sha256(body.encode()).hexdigest()


def fingerprint(state):
    h = sha256()
    for k, v in state.items():
        h.update(k.encode())
        h.update(v.detach().contiguous().cpu().numpy())
    return h.hexdigest()


def configure(sim, dest):
    args = native.arguments([str(sim.workload), str(dest), '--exe', str(prefix.source.EXE), '--runtime', 'bun',
                            *FLAGS, '--width', '192', '--depth', '3', '--shared-encoder', '--lr', '0.0001', '--kl-penalty', '.2',
                            '--entropy', '.003', '--length', '16', '--batch', '1024', '--epochs', '2',
                            '--device', 'cuda', '--seed', str(SEED), '--audit-workers', '9',
                            '--iterations', '1', '--parallel', '384'])
    raw = prefix.source.PARENTS[ARM].read_bytes()
    require(sha256(raw).hexdigest() == prefix.source.HASHES[ARM], 'Changed architecture source')
    # Use the pinned schema and architecture, initialize every parameter afresh.
    source = torch.load(BytesIO(raw), map_location='cpu', weights_only=True)
    torch.manual_seed(SEED)
    require(source['config']['width'] == args.width and source['config']['depth'] == args.depth
            and source['metadata']['teacher_free'] is True, 'Wrong architecture source')
    net = Policy(source['schema'], **source['config']).cuda()
    encoder_live.check(args, net, True)
    return net, args


def collect(sim, branch, net, args):
    games = len(branch.choices)
    settings = dict(runtime=args.runtime, parallel=384, seed=sim.spec['seed'],
                    maxSteps=native.POLICY_LIMIT, profile=True, bf16=True)
    jobs = [dict(index=i, corp='net', runner='net') for i in range(games)]
    graphs = native.RolloutGraphs(net, True, compact=True)
    with patch.object(native, 'Driver', branch.driver()):
        results, histories = native.play(settings, jobs, {'net': net}, sample=True, record=True,
                                         simulator=sim, graphs={'net': graphs}, packed_rollout=True,
                                         pinned_readback=True)
    require(not graphs.oom and all(r['winner'] in native.SEATS for r in results), 'Incomplete primary')
    branch.verify(sim.trace)
    if branch.cut:
        require(branch.signature() == ROOTS, 'Different live root or burn-in')
    checked = native.audit_games(sim.workload, args.runtime, args.audit_workers, results, sim.trace, sim.digests)
    require(len(checked) == games, 'Incomplete TS audit')
    return checked, histories


def pilot(kind, streams, schedule):
    start = perf_counter()
    dest = ROOT/kind
    sim, choices, _ = schedule
    branch = Branch(streams if kind == 'mixed' else {}, choices)
    net, args = configure(sim, dest)
    initial = fingerprint(net.state_dict())
    opt = native.native_optimizer(net, args.lr)
    rng = np.random.default_rng(SEED)
    checked, histories = collect(sim, branch, net, args)
    sequences, metrics = admit(branch, checked, histories)
    del histories
    torch.cuda.empty_cache()
    audited = perf_counter()
    host = Resident(sequences, net.spec, args.length, 'cpu', beliefs=False)
    cache, plan = encoder_live.stage(host, net.device, args, encoder_live.check(args, net, True))
    passes = []
    for _ in range(2):
        passes.append(native.epoch(net, opt, sequences, args, rng, rl=True, resident=cache, encoder=plan))
        native.check_queued_state(net, opt)
    encoder_live.finish(plan, opt, metrics['observations'], metrics['choices'], passes)
    final = fingerprint(net.state_dict())
    require(final != initial, 'Unchanged random initialization')
    dest.mkdir()
    record = dict(policy=kind, seed=SEED, initial=initial, final=final, audited=len(checked),
                  evidence=evidence_hash(checked, sim.trace), roots=branch.signature(), selected=sorted(branch.cut),
                  prefix_rows=sum(branch.before.values()), subgames=len(branch.cut),
                  full_deals=prefix.ORDINARY-len(branch.cut), lessons=len(checked)-prefix.ORDINARY,
                  metrics=metrics, passes=passes, rollout_and_audit_s=audited-start)
    torch.save(dict(schema=net.spec, config=net.config, model=net.state_dict(),
                    optimizer=opt.state_dict(), experiment=record), dest/'pilot.pt')
    record['seconds'] = perf_counter()-start
    with (dest/'evidence.json').open('x') as out:
        json.dump(dict(summary=record, audit=checked, actions=sim.trace), out, allow_nan=False)
    return record


def run(resume):
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    streams = {}
    def keep(seat):
        def save(i, rows):
            streams[i, seat] = rows
        return save
    admission = prefix.recover(ARM, corp=keep('corp'), runner=keep('runner'))
    require(admission['continued'] == 177 and admission['assigned'] == 215
            and admission['prefix_sha256'] == ROOTS, 'Changed root selection')
    if resume:
        saved = json.loads((ROOT/'roots.json').read_bytes())
        def fixed(entry):
            return {k: v for k, v in entry.items() if k not in ('seconds', 'replay_s')}
        require(fixed(saved) == fixed(admission), 'Changed recovery inputs')
    else:
        ROOT.mkdir()
        with (ROOT/'roots.json').open('x') as out:
            json.dump(admission, out, allow_nan=False)
    # Bind source artefacts for both arms before CUDA initialization.
    schedules = {kind: prefix._load(ARM) for kind in ('mixed', 'ordinary')}
    for kind, schedule in schedules.items():
        if resume and (ROOT/kind).exists():
            read_arm(kind)
            continue
        pilot(kind, streams, schedule)
        torch.cuda.empty_cache()


def read_arm(kind):
    directory = ROOT/kind
    data = json.loads((directory/'evidence.json').read_bytes())
    state = torch.load(directory/'pilot.pt', map_location='cpu', weights_only=True)
    summary = data['summary']
    require(summary['policy'] == kind and summary['seed'] == SEED and
            json.loads(json.dumps(state['experiment'])) == {k: v for k, v in summary.items() if k != 'seconds'}
            and summary['audited'] == prefix.GAMES and len(summary['passes']) == 2, 'Changed pilot')
    require(fingerprint(state['model']) == summary['final']
            and evidence_hash(data['audit'], data['actions']) == summary['evidence']
            and len(data['actions']) == len(data['audit']) == prefix.GAMES, 'Changed evidence or policy')
    live = summary['metrics']
    require(len(set(summary['selected'])) == len(summary['selected']) == summary['subgames']
            and summary['full_deals']+summary['subgames'] == prefix.ORDINARY
            and summary['lessons'] == prefix.GAMES-prefix.ORDINARY
            and sum(live['by_seat'].values()) == live['choices'] > 0
            and sum(map(len, data['actions'])) == summary['prefix_rows'] + live['observations']
            and all(p['steps'] == live['observations'] and p['choices'] == live['choices']
                    for p in summary['passes']), 'Incorrect prefix credit')
    for i, (audit, moves) in enumerate(zip(data['audit'], data['actions'], strict=True)):
        require(audit['deal'] == i and audit['winner'] in native.SEATS
                and audit['steps'] == audit['passes'] + len(moves), 'Incomplete evidence')
    return summary, data['audit']


def report():
    roots = json.loads((ROOT/'roots.json').read_bytes())
    output = {}
    audits = []
    for kind in ('mixed', 'ordinary'):
        summary, audit = read_arm(kind)
        audits.append(audit)
        if kind == 'mixed':
            selected = set(summary['selected'])
            require(len(selected) == roots['continued'] == 177 and selected <= prefix.candidates()
                    and summary['prefix_rows'] == sum(roots['burn_in'].values())
                    and summary['roots'] == roots['prefix_sha256'] == ROOTS, 'Changed roots')
        output[kind] = {k: v for k, v in summary.items() if k not in ('passes', 'selected')}
    require(output['mixed']['initial'] == output['ordinary']['initial']
            and output['mixed']['subgames'] == roots['continued'] and output['ordinary']['subgames'] == 0
            and output['ordinary']['prefix_rows'] == output['ordinary']['metrics']['continued_choices'] == 0,
            'Changed pilot assignment')
    equal = {i for i, (x, y) in enumerate(zip(*audits, strict=True)) if x['digest'] == y['digest']}
    output['matched_ordinary'] = len(equal-selected)
    output['matched_subgames'] = len(equal & selected)
    output['unassigned_winner_changes'] = sum(i not in selected and x['winner'] != y['winner']
                                              for i, (x, y) in enumerate(zip(*audits, strict=True)))
    output['reconstruction_s'] = roots['seconds']
    return output


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    task = p.add_mutually_exclusive_group()
    task.add_argument('--run', action='store_true')
    task.add_argument('--resume', action='store_true')
    args = p.parse_args()
    if args.run or args.resume:
        with device_lock():
            run(args.resume)
    print(json.dumps(report(), allow_nan=False))
