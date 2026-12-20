"""E851. One sustained course per E849 endpoint. Never restart a learner at a block boundary.

The staged warm_rate module is a small binding to a pinned manifest. The same
recipe is used by the operator for prefix and terminal evidence. No worker
selects its rate using wins or the current state of the other learner.
"""
from copy import copy
import json
from pathlib import Path

import circuit_parents as source
from circuit_parents import BASE, LANES, PROFILE, digest, require
from circuit_registration import ROUNDS, WORKLOAD_BYTES, WORKLOADS


SEEDS = {'circuit-a': (1381, 1399), 'circuit-b': (1409, 1423)}
MID = ROUNDS // 2
FAST = 2 * BASE
ENTROPY = .003
# One learner on each GPU continues at the old rate. Reverse the order on B.
TREATMENT = {'circuit-a': 1, 'circuit-b': 0}


def rate(name, slot):
    require(name in SEEDS and type(slot) is int and slot in (0, 1), 'Unknown circuit slot')
    return FAST if slot == TREATMENT[name] else BASE


def checkpoint(root, slot):
    """The prefix archive carries lane 0. The sealed input bundle carries both."""
    rate(root.name, slot)
    return root/'scratch.pt' if slot == 0 else Path('.neural/study')/root.name/'lane1.pt'


def check_workloads(name, lane, raw, sibling, small):
    require(name in SEEDS and lane in LANES and type(small) is bool and raw != sibling,
            'Expected independent chances')
    if small:
        return
    slot = LANES.index(lane)
    require(len(raw) == len(sibling) == WORKLOAD_BYTES
            and digest(raw) == WORKLOADS[f'{name}-{slot}']
            and digest(sibling) == WORKLOADS[f'{name}-{1-slot}'], 'Changed circuit registrations or deals')


class Course:
    def __init__(self, manifest, pin):
        self.parents = source.decode(manifest, pin)
        require(set(self.parents) == set(SEEDS) == set(TREATMENT), 'Wrong circuit origins')
        self.previous = {p['workload'] for pair in self.parents.values() for p in pair.values()}
        require(len(self.previous) == 4 and self.previous.isdisjoint(WORKLOADS.values())
                and len(set(WORKLOADS.values())) == 4, 'Repeated training schedule')
        new = {s for seeds in SEEDS.values() for s in seeds}
        require(len(new) == 4 and all(p['seed'] not in new for pair in self.parents.values()
                                      for p in pair.values()), 'Repeated training seed')

    def assignment(self, seed, lane, workload):
        require(type(seed) is int and lane in LANES, 'Invalid circuit assignment')
        slot = LANES.index(lane)
        job, = [k for k, seeds in SEEDS.items() if seed == seeds[slot]]
        require(workload not in self.previous, 'Repeated parent workload')
        return dict(parent=self.parents[job][lane].copy(), seed=seed, workload=workload,
                    rate=rate(job, slot), entropy=ENTROPY, shared=True)

    def stage(self, seed, origin, dest, base, profile, teacher_free):
        job, = [k for k, seeds in SEEDS.items() if seed == seeds[0]]
        require(teacher_free is True and profile == PROFILE and base['version'] == 2
                and origin.resolve(strict=True) == origin.absolute() and origin.is_file()
                and dest.name == 'scratch.partial' and dest.parent.name == job
                and not dest.is_symlink(), 'Invalid circuit handoff')
        raw = origin.read_bytes()
        source.admit(self.parents[job]['lane0'], job, 'lane0', raw)
        dest.write_bytes(raw)

    def admit(self, args, spec, raw, rounds):
        lane, root = args.output.name, args.output.parent
        slot = LANES.index(lane)
        small = args.device == 'cpu'
        record = self.assignment(args.seed, lane, digest(raw))
        require(root.name in SEEDS and args.seed == SEEDS[root.name][slot]
                and args.checkpoint == checkpoint(root, slot)
                and args.checkpoint.resolve(strict=True) == args.checkpoint.absolute()
                and args.workload == root/(lane+'-workload.json')
                and len(rounds) == args.iterations
                and all(r['seed'] == f'{root.name}-{slot}/{i}/0' and r['games'] == (2 if small else 432)
                        for i, r in enumerate(rounds))
                and not args.transfer and spec['profile'] == PROFILE and args.device in ('cpu', 'cuda')
                and args.lr == record['rate'] and args.epochs == 2 and args.length == 16 and args.batch == 1024
                and args.kl_penalty == .2 and args.entropy == ENTROPY
                and all(getattr(args, k, False) is True for k in (
                    'forced_passes', 'current_links', 'ppo_no_prefill', 'stream_audit', 'persistent_audit',
                    'overlap_credit', 'catalogue_padding', 'packed_rollout', 'defer_hashes', 'repair_mismatches'))
                and not any(hasattr(args, k) for k in ('conversion_rounds', 'runner_critic', 'block_sample',
                                                      'resume', 'resumable', 'queued_ppo'))
                and (args.iterations, args.parallel, args.audit_workers)
                    == ((4, 2, 2) if small else (ROUNDS, 384, 12)), 'Changed circuit training settings')
        check_workloads(root.name, lane, raw, (root/(LANES[1-slot]+'-workload.json')).read_bytes(), small)
        source.admit(record['parent'], root.name, lane, args.checkpoint.read_bytes())
        return record

    def ppo_args(self, args, record):
        lane, name = args.output.name, args.output.parent.name
        require(record == self.assignment(args.seed, lane, record['workload']) and name in SEEDS
                and args.seed == SEEDS[name][LANES.index(lane)] and args.lr == record['rate']
                and args.epochs == 2 and args.entropy == ENTROPY, 'Wrong circuit arm')
        return copy(args)

    def check_conversion(self, folder, saved, meta, count, switch):
        record = self.assignment(saved['seed'], folder.name, saved['workload_sha256'])
        slot = LANES.index(folder.name)
        require(switch is None and saved['iterations'] == count and count in (4, ROUNDS)
                and folder.parent.name in SEEDS and saved['seed'] == SEEDS[folder.parent.name][slot]
                and saved['checkpoint_sha256'] == record['parent']['checkpoint']
                and saved['lr'] == record['rate'] and saved['entropy'] == ENTROPY and saved['epochs'] == 2
                and meta.get('warm_rate') == record and meta['source'] == saved['checkpoint']
                and Path(saved['checkpoint']) == checkpoint(folder.parent, slot)
                and all('conversion_rounds' not in s and s.get('ppo_no_prefill') is True
                        for s in (saved, meta)), 'Wrong circuit endpoint')
        rows = map(json.loads, folder.with_suffix('.log').read_bytes().splitlines())
        timers = [r for r in rows if 'total_s' in r]
        require(len(timers) == count and all(t.get('warm_rate') == record and t.get('ppo_no_prefill') is True
                and t.get('effective_lr') == record['rate'] and t.get('effective_entropy') == ENTROPY
                for t in timers), 'Wrong circuit prefix')


def binding(manifest):
    """Pin ancestry inside the package. Importing the worker never opens a mutable sidecar."""
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from circuit_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from circuit_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
