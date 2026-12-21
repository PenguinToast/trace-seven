"""E1186. A teacher-free Corp response to one fixed Scratch Runner.

The paired E1187 screen distinguishes targeted adaptation from transfer.
This file never acquires a worker. Use response_smoke.py for CPU checks.
"""
import argparse
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
from time import perf_counter
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model
import native_resume
import response_plan as plan
from response_plan import digest, canonical, require, ACTIVE, TRAIN
import specialist_trial as trial
from specialist_trial import native, RECIPE


STUDY = 'c923cbe8c0b1cecd84e356cf26d335d9317455999791183a052bcc032fae1e1f'
LINUX = '85b3447f9f49ef01891d233492e1980c42bf79a7bea975b085b2dc45e4f70bd8'
WINDOWS = '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737'


def assignment(spec, parent, opponent, smoke, *, folder=plan.BASE):
    require(digest(canonical(spec)) == STUDY and parent in ACTIVE and opponent in ACTIVE[parent]
            and type(smoke) is bool, 'Unregistered response or training rival')
    pins = plan.parents(folder)
    return dict(study=STUDY, parent=pins[parent]['checkpoint'], runner=pins[opponent]['checkpoint'],
                workload=spec['pins'][parent]['smoke' if smoke else 'full'], seed=TRAIN[parent],
                updates=plan.SMOKE[0] if smoke else plan.ROUNDS, teacher_free=True, smoke=smoke)


def restore_moments(net, opt, path, initial):
    # The original E842 initializer only permits older parents. Keep its
    # checked parameter ordering and optimizer validation for these starts.
    parent = next((p for k, p in plan.parents(path.parent).items() if k in ACTIVE and p['checkpoint'] == initial), None)
    raw = path.read_bytes()
    require(parent and digest(raw) == initial and not opt.state, 'Unknown response parent')
    state = torch.load(BytesIO(raw), weights_only=True, map_location='cpu')
    names = native_resume._names(net, opt)
    params = dict(net.named_parameters())
    require(state['schema'] == net.spec and state['config'] == net.config
            and state['step'] == 2*parent['update'] and state['metadata']['teacher_free'] is True
            and names == [list(params)] and [k for k in state['model'] if k in params] == names[0]
            and all(torch.equal(p.detach().cpu(), state['model'][k]) for k, p in params.items())
            and all(step['step'].item() == parent['adam_steps'] for step in state['optimizer']['state'].values()),
            'Different response optimizer or learner')
    native_resume._optimizer(state, net, opt, names, True)


def commitment(previous, parent, i, binding, proof, audit, actions):
    """Bind both seats and every accepted action without mixing in clocks."""
    return digest(canonical([previous, parent, i, binding, proof, audit, actions]))


class Response(trial.Specialists):
    """Use E842's paired dispatch and full referee, but fit only the Corp."""
    def __init__(self, target, binding, previous):
        super().__init__('response')
        self.target = target
        self.binding = binding
        self.previous = previous
        self.chain = binding['parent']

    def begin(self, args, net, opt, rng, graphs, boundary, rounds, teacher_free, treatment, library):
        b = self.binding
        require(teacher_free is True and treatment == RECIPE and library and boundary
                and boundary.initial == b['parent'] and boundary.workload == b['workload']
                and len(rounds) == b['updates'] and all(r['games'] == trial.GAMES for r in rounds)
                and args.seed == b['seed'] and args.epochs == 2 and args.lr == 3e-6
                and args.kl_penalty == .2 and args.entropy == .003 and args.packed_rollout
                and not args.transfer and bool(boundary.start) == bool(self.previous),
                'Changed response recipe or parent')
        if boundary.start:
            data = args.resume.read_bytes()
            require(digest(data) == self.previous == args.resume_sha256, 'Changed response generation')
            meta = torch.load(BytesIO(data), map_location='cpu', weights_only=True)['metadata']
            require(meta.get('specialist') == 'corp' and meta.get('response') == b,
                    'Resume changed frozen opponent or experiment')
            self.chain = meta['response_chain']
            require(native_resume._digest(self.chain), 'Invalid response history')
        raw = self.target.read_bytes()
        require(digest(raw) == b['runner'] != b['parent'], 'Changed opposing Runner')
        # Constructing the frozen network initializes CPU parameters before
        # loading them. Do not charge these draws to the learner on resume.
        with torch.random.fork_rng(devices=[]):
            runner, state = model.load(BytesIO(raw), net.spec, net.device)
        require(state['metadata']['teacher_free'] is True and state['step'] == 480
                and runner.spec == net.spec and runner.config == net.config, 'Wrong Runner provenance')
        self.args, self.rounds, self.boundary = args, rounds, boundary
        self.library, self.index = library, boundary.start
        # E842 refreshes the inference copy before each primary. Its source
        # never has an optimizer and never consumes a training sequence.
        runner.eval().requires_grad_(False)
        self.agents = dict(corp=(net, opt, rng), runner=(runner,))
        self.peer = deepcopy(runner)
        self.graph = native.RolloutGraphs(self.peer, args.bf16, compact=args.compact_graphs) if graphs else None
        self.roles = ('runner',)*trial.GAMES

    def update(self, i, prepared, results, trajectories, sim, checked, start):
        require(self.index == self.active == i and len(results) == trial.GAMES, 'Incomplete response rollout')
        groups, proof = trial.partition(prepared, results, trajectories, sim, checked)
        net, opt, rng = agent = self.agents['corp']
        metrics = trial.learn(self.args, self.library, agent, groups['corp'], proof['decisions']['corp'])
        snapshot = self.boundary.snapshot(net, opt, rng, i, self.rounds[i], True, checked,
                                          proof['rollout_sha256'], proof['behavior_sha256'])
        parent = self.previous or self.binding['parent']
        self.chain = commitment(self.chain, parent, i, self.binding, proof, snapshot['audit'], sim.trace)
        file = self.args.output/f'{i:04d}.pt'
        require(not file.exists(), 'Existing response checkpoint')
        native.save(file, net, opt, (i+1)*2, teacher_free=True, profile=net.spec['profile'],
                    games=(i+1)*trial.GAMES, source=self.boundary.source, specialist='corp',
                    before_publish=self.boundary.sync, response=self.binding, response_chain=self.chain,
                    proof=proof, resume=snapshot, **RECIPE)
        pin = trial.digest(file)
        row = dict(index=i, checkpoint=pin, previous=parent, chain=self.chain,
                   binding=self.binding, proof=proof, training=metrics, seconds=perf_counter()-start,
                   wins=sum(r['winner']=='corp' for r in results))
        trial.publish(file.with_suffix('.response.json'), row)
        self.index, self.active, self.previous = i+1, None, pin


def run(root, spec, parent, target, output, exe, *, smoke=False, restart=None):
    b = assignment(spec, parent, target, smoke, folder=root)
    require(not output.exists(), 'Use a fresh segment directory')
    workload = root/(parent+('-smoke' if smoke else '')+'.json')
    flags = ('--forced-passes --current-links --captions --stream-audit --repair-mismatches '
             '--joint-recovery --persistent-audit --overlap-credit --resident --catalogue-padding '
             '--queued-ppo --ppo-no-prefill --bf16 --cuda-graphs --compact-graphs --packed-rollout '
             '--pinned-readback --defer-hashes --resumable --shared-encoder --carry-adam '
             '--lr 3e-6 --kl-penalty .2 --entropy .003 --length 16 --batch 1024 --epochs 2 '
             '--device cuda --audit-workers 9 --parallel 384').split()
    args = native.arguments([str(workload), str(output), '--runtime', 'bun', '--exe', str(exe),
                             '--checkpoint', str(root/(parent+'.pt')), '--seed', str(b['seed']),
                             '--iterations', str(b['updates']), *flags])
    require(trial.digest(args.checkpoint) == b['parent'] and trial.digest(args.workload) == b['workload'],
            'Changed response inputs')
    if smoke:
        require(not torch.cuda.is_available() and trial.digest(exe) == WINDOWS, 'Expected the CPU fixture')
        args.device, args.parallel, args.audit_workers = 'cpu', plan.SMOKE[1], 2
        args.bf16 = args.cuda_graphs = args.compact_graphs = args.pinned_readback = False
    else:
        require(trial.digest(exe) == LINUX, 'Changed Linux actor')
    if restart:
        args.resume, args.resume_sha256 = restart
        args.checkpoint = None
    response = Response(root/(target+'.pt'), b, restart[1] if restart else None)
    with patch.object(native_resume, 'start_with_moments', restore_moments), \
            patch.object(trial, 'GAMES', plan.SMOKE[1] if smoke else 432):
        native.run(args, specialists=response)
    require(response.index == b['updates'] and response.active is None
            and trial.digest(root/(target+'.pt')) == b['runner'], 'Lost response or changed target')
    return response.previous
