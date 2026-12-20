"""E900. Continue all four teacher-free E859 streams at their existing rates.

Only the operator seals verified terminal archives. The learner authenticates
the bytes before load, then checks embedded provenance and AdamW state.
"""
from pathlib import Path
from types import FunctionType

import relay_parents as prior
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from stride_registration import SEEDS


PLAN = 'e5083cecbbbd591dba3c92c2d33c9f2040745660f91aa92392dbfb47d85a3d62'
LAUNCH = 'e1ba6264c93b00fd15486dfbbb9feb0905ae0f637d09920e956a4cbb7586f5e1'
INPUTS = 'a2350c6e3316d3ffbc4b6ccea18fc078e63a6983c545fbee9b047e35ac90f7e9'
MANIFEST = '7a16bb248204c418c31aa96f54847cea65ab4710f8af179bae7d809fc19b73e6'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
# digest(canonical(lineage(course, job, lane))) from the signed E859 input.
# Endpoint hashes and optimizer ages can only come from the terminal report.
ORIGINS = {
    'stride-a': ('0867e5950eb91fa8b2eedcf5e24cadf01b523e054d0f4ba830d7a7e8cbd54444',
                 '2fd5134a04e2c1d5d32fcdb3c7c3c6b1bc2806f7a39274a20a3f5cb58a42fd47'),
    'stride-b': ('1799fe8f86ef8131c5ae121ccd1a6c72b597815bdc83f9281bcde804841bde97',
                 'b03be670ff30ce3857af07a3f81b1176408623ff57f6091280b9cc048c77a10d'),
}


def lineage(course, job, lane):
    """Commit to the previous assignment including its own parent and AdamW age."""
    import relay_rule as rule
    require(job in ORIGINS and lane in LANES, 'Unknown stride assignment')
    source, slot = 'relay-' + job[-1], LANES.index(lane)
    seed, workload = rule.SEEDS[source][slot], rule.WORKLOADS[f'{source}-{slot}']
    origin = course.assignment(seed, lane, workload)
    start = origin['parent']
    return dict(job=source, lane=slot, seed=seed, workload=workload, worker=WORKER, update=ROUNDS,
                initial=start['checkpoint'], initial_steps=start['adam_steps'], rate=origin['rate'],
                origin=digest(canonical(origin)))


def _checks():
    """Bind the pinned worker checks without mutating the E859 package reader."""
    def check(ok, message):
        if not ok:
            raise ValueError(message.replace('E851', 'E859').replace('relay', 'stride'))

    env = dict(vars(prior), PLAN=PLAN, LAUNCH=LAUNCH, ORIGINS=ORIGINS, require=check)
    for fn in (prior._check, prior.decode, prior.admit, prior._extract, prior.restore):
        env[fn.__name__] = FunctionType(fn.__code__, env, fn.__name__, fn.__defaults__)
    return env['decode'], env['admit'], env['_extract'], env['restore']


decode, admit, _extract, _restore = _checks()


def restore(model, opt, state, args, record):
    job, lane = args.output.parent.name, args.output.name
    require(job in SEEDS and lane in LANES and record['seed'] == SEEDS[job][LANES.index(lane)]
            and record['rate'] == record['parent']['rate'], 'Changed stride seed or inherited rate')
    _restore(model, opt, state, args, record)


def seal(attempt):
    """Require the live E859 receipts, full audit and signed input before extraction."""
    import heads_replicates as heads
    import relay_results as results
    attempt = Path(attempt)
    study, root = results.protocol(), results.plan.TARGET
    require((study.manifest, study.launch, study.rounds) == (PLAN, LAUNCH, ROUNDS)
            and attempt.resolve(strict=True) == attempt.absolute()
            and attempt.parent.resolve() == root.resolve(strict=True), 'Wrong E859 attempt')
    receipts = heads.receipts(attempt/'campaign.log', attempt, study=study)
    report = results.report(attempt)
    signed, course, pins = results.plan._sealed(root)
    require((signed['plan'], signed['launch'], signed['inputs'], signed['origins']) ==
            (PLAN, LAUNCH, INPUTS, MANIFEST) and pins['native.py'] == WORKER
            and report['games'] == 4*ROUNDS*432, 'Wrong E859 package or terminal')
    parents = {}
    for i, (job, device) in enumerate(zip(ORIGINS, report['devices'], strict=True)):
        name = 'relay-' + job[-1]
        require(device['slot'] == i and device['job'] == name and device['archive'] == receipts[name]
                and set(device['training']) == set(device['endpoints']) == set(LANES)
                and device['games'] == 2*ROUNDS*432, 'Wrong E859 device')
        pair = parents[job] = {}
        for lane in LANES:
            base = lineage(course, job, lane)
            stats = device['training'][lane]
            require(stats['seed'] == base['seed'] and stats['parent'] == base['initial']
                    and stats['rate'] == base['rate'] and stats['updates'] == ROUNDS
                    and stats['games'] == ROUNDS*432 and stats['epochs'] == 2, 'Changed E859 lane')
            pair[lane] = dict(base, adam_steps=stats['steps'], archive=device['archive'],
                              checkpoint=device['endpoints'][lane])
    raw = canonical(dict(version=1, updates=ROUNDS, plan=PLAN, launch=LAUNCH,
                         report=digest(canonical(report)), parents=parents))
    decode(raw, digest(raw))
    return raw, {job: _extract(attempt/(pair['lane0']['job']+'.tar.gz'), job, pair)
                 for job, pair in parents.items()}
