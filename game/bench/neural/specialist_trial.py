"""E842. Train two full Scratch policies on opposite sides of one audited game.

The native driver owns all simulations, repairs and credit. Never pass a
Runner tape to Corp PPO or vice versa. A generation consists of both saves
and their joint receipt. A lone seat checkpoint cannot resume the pair.
"""
import argparse
from copy import copy, deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from time import perf_counter

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_live
from lagged_actors import use_opponent
from lagged_credit import identify, local_roles
import native
import native_schedule
from native_resume import Boundary, start_with_moments
from paired_actor import SEATS, _verify
from resident import Resident
from stream_fixture import require

ROOT = Path('.neural/specialist-e842')
COUNT, GAMES = 24, 432
RECIPE = dict(queued_ppo=True, shared_encoder=True, catalogue_padding=True,
              carry_adam=True, ppo_no_prefill=True)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def checkpoint(folder, side, i):
    return folder.with_name(folder.name+'-'+side)/f'{i:04d}.pt'


def arguments(arm, folder):
    import e769_inputs as source
    import encoder_matched
    argv = encoder_matched.command(source.ROOT, arm+'-graph', folder,
                                   seeds=source.plan().seeds, iterations=COUNT)
    argv[argv.index('--exe')+1] = str(source.EXE)
    argv[argv.index('--checkpoint')+1] = str(source.PARENTS[arm])
    return native.arguments(argv+['--carry-adam'])


def partition(prepared, results, tapes, sim, checked):
    sequences, masks, rollout, behavior, decisions, info = prepared
    n = len(results)
    require(checked['streamed'] is True and n > 0 and n == len(checked['checked'])
            and len(sequences) == len(tapes) == 2*n and not masks and not info,
            'Expected complete ordinary audited games')
    for j, (result, audit, trace, stamp) in enumerate(zip(
            results, checked['checked'], sim.trace, sim.digests, strict=True)):
        pair = sequences[2*j:2*j+2]
        seats = tapes[2*j:2*j+2]
        require(result['i'] == audit['deal'] == j and result['winner'] == audit['winner'] in SEATS
                and stamp == audit['digest'] and len(trace) == audit['steps']-audit['passes'],
                'Incomplete accepted game')
        for side, seq, tape in zip(SEATS, pair, seats, strict=True):
            require(tape.rotation == (j, side, side == 'runner')
                    and seq.result == (1 if result['winner'] == side else -1),
                    'Wrong policy or result for seat')
        _verify(pair, seats, trace, stamp)
    groups = {side: sequences[i::2] for i, side in enumerate(SEATS)}
    rows = {s: sum(len(h.rows) for h in group) for s, group in groups.items()}
    choices = {s: sum(int(row[1] > 1) for h in group for row in h.rows) for s, group in groups.items()}
    require(min(choices.values()) > 0 and sum(choices.values()) == decisions, 'Changed decisions')
    return groups, dict(rows=rows, decisions=choices, rollout_sha256=rollout.hexdigest(),
                        behavior_sha256=behavior.hexdigest(),
                        by_seat={s: native._hash_behavior(v, {}).hexdigest() for s, v in groups.items()})


def learn(args, library, agent, histories, choices):
    net, opt, rng = agent
    start = perf_counter()
    host = Resident(histories, net.spec, args.length, 'cpu', beliefs=False)
    cache, encoder = encoder_live.stage(host, net.device, args, library)
    epochs = []
    net.configure_indexing('padding')
    try:
        for _ in range(2):
            with native_schedule.epoch_scope(opt, effective_lr=args.lr, ppo_no_prefill=args.ppo_no_prefill):
                epochs.append(native.epoch(net, opt, histories, args, rng, rl=True, resident=cache, encoder=encoder))
            native.check_queued_state(net, opt)
    finally:
        net.configure_indexing('dense')
    counts = encoder_live.finish(encoder, opt, sum(len(h.rows) for h in histories), choices, epochs)
    return dict(ppo=epochs, encoder=counts, seconds=perf_counter()-start)


def publish(file, receipt):
    temp = file.with_suffix('.partial')
    with temp.open('xb') as f:
        f.write(json.dumps(receipt, sort_keys=True, allow_nan=False).encode())
        f.flush()
        os.fsync(f.fileno())
    require(not file.exists(), 'Existing specialist generation')
    temp.rename(file)


def restart(args, folder, stage, sha):
    path = folder/f'{stage:04d}.pair.json'
    raw = path.read_bytes()
    require(sha256(raw).hexdigest() == sha, 'Changed specialist pair')
    row = json.loads(raw)
    require(row['iteration'] == stage and set(row['checkpoints']) == set(SEATS)
            and len(set(row['checkpoints'].values())) == 2, 'Wrong pair cursor or seats')
    jobs = {}
    for side in SEATS:
        job = copy(args)
        job.resume, job.resume_sha256 = checkpoint(folder, side, stage), row['checkpoints'][side]
        job.checkpoint = None
        require(digest(job.resume) == job.resume_sha256, 'Unpaired specialist bytes')
        jobs[side] = job
    return jobs, row


class Specialists:
    def __init__(self, arm, restore=None):
        self.arm, self.restore = arm, restore
        self.active = None

    def begin(self, args, model, opt, rng, graphs, boundary, rounds, teacher_free, treatment, library):
        import e769_inputs as source
        require(teacher_free is True and treatment == RECIPE and library and boundary
                and boundary.initial == source.HASHES[self.arm] and boundary.workload == source.PINS[self.arm]
                and all(r['games'] == GAMES for r in rounds) and len(rounds) == COUNT
                and args.stream_audit and args.repair_mismatches and args.joint_recovery
                and args.packed_rollout and args.epochs == 2 and not args.transfer
                and bool(boundary.start) == bool(self.restore), 'Changed E842 parent or recipe')
        self.args, self.boundary, self.rounds, self.library = args, boundary, rounds, library
        self.index = boundary.start
        shuffle = np.random.default_rng(args.seed)
        if self.restore is None:
            runner = deepcopy(model)
            optimizer = native.native_optimizer(runner, args.lr)
            start_with_moments(runner, optimizer, args.checkpoint, boundary.initial)
            self.parents = dict.fromkeys(SEATS, boundary.initial)
        else:
            jobs, pair = self.restore
            other = jobs['runner']
            restart = Boundary(other, args.workload.read_bytes())
            runner, state = restart.read(other, model.spec, rounds)
            corp = torch.load(args.resume, weights_only=True, map_location='cpu')
            for side, saved in zip(SEATS, (corp, state), strict=True):
                meta = saved['metadata']
                require(meta['specialist'] == side and meta['teacher_free'] is True
                        and meta['proof'] == pair['proof'] and meta['parents'] == pair['parents']
                        and all(meta[k] == v for k, v in RECIPE.items())
                        and meta['resume']['audit'] == corp['metadata']['resume']['audit'],
                        'Changed specialist receipt or mismatched seats')
            require(restart.initial == boundary.initial and restart.start == self.index == pair['iteration']+1
                    and runner.config == model.config, 'Changed specialist restart')
            optimizer = native.native_optimizer(runner, args.lr)
            restart.restore(runner, state, optimizer, shuffle)
            self.parents = pair['checkpoints']
        self.agents = dict(corp=(model, opt, rng), runner=(runner, optimizer, shuffle))
        # The second actor cannot mutate while a provisional trajectory or TS
        # replacement is in flight. Keep its learner and optimizer separate.
        self.peer = deepcopy(runner).eval().requires_grad_(False)
        self.graph = native.RolloutGraphs(self.peer, args.bf16, compact=args.compact_graphs) if graphs else None
        self.roles = ('runner',)*GAMES

    def play(self, settings, jobs, nets, *, simulator, graphs, **kw):
        roles = local_roles(jobs, self.roles)
        ids = [j['index'] for j in jobs]
        require(settings['seed'] == self.rounds[self.index]['seed']
                and nets == {'net': self.agents['corp'][0]} and kw['record'] and kw['sample']
                and kw['packed_rollout'] and not kw.get('pipeline') and not kw['record_menu'],
                'Changed paired rollout')
        if simulator.shadow:
            require(self.active is None and ids == list(range(GAMES)), 'Duplicate physical rollout')
            self.active = self.index
            self.peer.load_state_dict(self.agents['runner'][0].state_dict(), strict=True)
            self.peer.eval()
            if self.graph:
                self.graph.invalidate_catalog()
                graphs['net'].invalidate_catalog()
        else:
            require(self.active == self.index and simulator.reference and simulator.retry == ids,
                    'Missing frozen pair during TS repair')
        kw['record_order'] = True
        with use_opponent(self.peer, self.graph, roles):
            results, tapes = native.play(settings, jobs, nets, simulator=simulator, graphs=graphs, **kw)
        require(not graphs or not (graphs['net'].oom or self.graph.oom), 'Paired actor graph allocation failed')
        identify(jobs, results, tapes, roles)
        return results, tapes

    def update(self, i, prepared, results, trajectories, sim, checked, start):
        require(self.index == self.active == i and len(results) == GAMES, 'Wrong active generation')
        groups, proof = partition(prepared, results, trajectories, sim, checked)
        training = {s: learn(self.args, self.library, self.agents[s], groups[s], proof['decisions'][s])
                    for s in SEATS}
        outputs = {}
        for side, (model, optimizer, rng) in self.agents.items():
            file = checkpoint(self.args.output, side, i)
            snapshot = self.boundary.snapshot(model, optimizer, rng, i, self.rounds[i], True, checked,
                                              proof['rollout_sha256'], proof['behavior_sha256'])
            native.save(file, model, optimizer, 2*(i+1), teacher_free=True, profile=model.spec['profile'],
                        games=(i+1)*GAMES, source=self.boundary.source, before_publish=self.boundary.sync,
                        specialist=side, parents=self.parents, proof=proof, resume=snapshot, **RECIPE)
            outputs[side] = digest(file)
        require(len(set(outputs.values())) == 2, 'Missing separate learner')
        row = dict(iteration=i, parents=self.parents, checkpoints=outputs, proof=proof,
                   training=training, total_s=perf_counter()-start)
        publish(self.args.output/f'{i:04d}.pair.json', row)
        self.parents, self.active, self.index = outputs, None, i+1
        print(json.dumps(dict(iteration=i, checkpoints=outputs, seconds=row['total_s'],
                              decisions=proof['decisions'])), flush=True)


def run(arm, *, resume=None, sha=None, output=None):
    import e769_inputs as source
    from actor_exchange import device_lock
    folder = output or ROOT/'fit'/arm
    require(folder.resolve().is_relative_to(ROOT.resolve()) and folder.resolve() == folder.absolute()
            and not folder.exists() and all(not checkpoint(folder, s, 0).parent.exists() for s in SEATS),
            'Expected unused specialist folders')
    require(bool(resume) == bool(sha) and (not resume or output), 'Use a fresh segment for the trusted pair')
    args = arguments(arm, folder)
    restore = None
    if resume:
        index = int(resume.name.split('.')[0])
        require(resume.name == f'{index:04d}.pair.json', 'Expected a pair receipt')
        restore = restart(args, resume.parent, index, sha)
        args = restore[0]['corp']
    require(digest(args.exe) == source.SIM and digest(args.workload) == source.PINS[arm]
            and (restore or digest(args.checkpoint) == source.HASHES[arm]), 'Changed E769 inputs')
    pair = Specialists(arm, restore)
    with device_lock():
        native.run(args, specialists=pair)
    require(pair.index == COUNT and pair.active is None, 'Incomplete specialist training')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--train', choices='ab', required=True)
    parser.add_argument('--output', type=Path)
    parser.add_argument('--resume', type=Path)
    parser.add_argument('--sha256')
    a = parser.parse_args()
    run(a.train, resume=a.resume, sha=a.sha256, output=a.output)
