"""E983. Match each 3e-6 parent with its own 6e-6 fork, reversing order on B."""
import re

import circuit_rule
import forecast_rule as pair
import tempo_parents as source
from tempo_parents import BASE, LANES, PROFILE, digest, require, _bind
from tempo_registration import SEEDS, MID, ROUNDS, WORKLOADS, WORKLOAD_BYTES

TREATMENT = {'tempo-a': 1, 'tempo-b': 0}
ENTROPY = .003
PARENTS = '47530d774bdaf9b535dd38d679afe8febb2a7d4f53820f3b5c370c122b4c0dd8'
rate = _bind(circuit_rule.rate, SEEDS=SEEDS, TREATMENT=TREATMENT)
_job = _bind(pair._job, SEEDS=SEEDS)
check_workloads = _bind(pair.check_workloads, SEEDS=SEEDS, WORKLOADS=WORKLOADS)


def checkpoint(root, slot):
    rate(root.name, slot)
    return root/'scratch.pt'


class Course:
    # Keep the paired opening, but apply the actual LR to AdamW at restore
    # and on every update. No forecast head, labels or loss are installed.
    __init__ = _bind(pair.Course.__init__, SEEDS=SEEDS, WORKLOADS=WORKLOADS, TREATMENT=TREATMENT,
                     source=source, _job=_job)
    stage = _bind(pair.Course.stage, source=source, _job=_job)
    ppo_args = _bind(circuit_rule.Course.ppo_args, SEEDS=SEEDS)
    check_conversion = _bind(circuit_rule.Course.check_conversion, SEEDS=SEEDS,
                             checkpoint=checkpoint, ROUNDS=ROUNDS)

    def assignment(self, seed, lane, workload):
        job = _job(seed)
        require(lane in LANES and isinstance(workload, str) and re.fullmatch('[0-9a-f]{64}', workload)
                and workload not in self.previous, 'Invalid rate lane or repeated workload')
        return dict(parent=self.parents[job].copy(), seed=seed, workload=workload,
                    rate=rate(job, LANES.index(lane)), entropy=ENTROPY, shared=True)

    def admit(self, args, spec, raw, rounds):
        lane, root = args.output.name, args.output.parent
        slot = LANES.index(lane)
        record = self.assignment(args.seed, lane, digest(raw))
        small = args.device == 'cpu'
        require(root.name == _job(args.seed) and args.checkpoint == checkpoint(root, slot)
                and args.checkpoint.resolve(strict=True) == args.checkpoint.absolute()
                and args.workload == root/(lane+'-workload.json') and len(rounds) == args.iterations
                and (small or len(raw) == WORKLOAD_BYTES)
                and all(r['seed'] == f'{root.name}-0/{i}/0' and r['games'] == (2 if small else 432)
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
                    == ((4, 2, 2) if small else (ROUNDS, 384, 12)), 'Changed rate pilot recipe')
        sibling = root/(LANES[1-slot]+'-workload.json')
        check_workloads(root.name, lane, raw, sibling.read_bytes(), small)
        source.admit(record['parent'], root.name, args.checkpoint.read_bytes())
        return record


def binding(manifest):
    pin = digest(manifest)
    Course(manifest, pin)
    raw = f'''from tempo_rule import Course, SEEDS, BASE, WORKLOADS, TREATMENT
from tempo_parents import restore
from stream_epoch import verify

course = Course({manifest!r}, {pin!r})
assignment, stage, admit = course.assignment, course.stage, course.admit
ppo_args, check_conversion = course.ppo_args, course.check_conversion
'''.encode()
    compile(raw, 'warm_rate.py', 'exec')
    return raw
