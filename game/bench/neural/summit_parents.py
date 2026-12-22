"""E1293. Continue all four terminal Ascent checkpoints at their original rates."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = '14d6a07ec338ef7798e430426bcfb5a35df0ce7b9135185a4ea07f06352f5ba2'
LAUNCH = 'f82969f57967407c186b6d6809e428c7f4860f78465589427fd61658aef609a6'
INPUTS = '5ac0961ff715f766a32f411bd1cb6f6f8439bf5a91396add1b81d7d0c655ef19'
MANIFEST = 'a59dc03ca211f1f9cc55009693f67d91a58ba85a52b784296458a5cd644664e9'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = 'b987e56a25ebade41185a202be833116315fc38a333a792297c5e162bd7f8e68'
PARENTS = 'a2c6bb5d8c008449a9ea451f1b7fae614038f07b1cea50b14db314dabe113097'
ORIGINS = {
    'summit-a': ('5a94bf08dde77a86b4ba99f9fad1030ee82c88f0f2ab81ebdda6018d82b6bb88',
                 '84b1c4114720d9b3809a2e88e1212e84bb3431d20027f64ef0d9861692a65d60'),
    'summit-b': ('58dfaec304c36119d237ea5e2ab3169a0d5aff72892765321e0cf65d96ca4edc',
                 '725ae4fd75f21ae765c38e16a15916bb024354ad577297e6dda1e2de157b1b1b'),
}

source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                      report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from summit_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import ascent_rule
    return source.lineage(course, ascent_rule, job, lane)


def seal(attempt):
    import ascent_results
    import ascent_rule
    require(REPORT and source.report == REPORT, 'Expected the verified E1268 terminal report')
    raw, blobs = source.seal(attempt, ascent_results, ascent_rule, 'ascent.verified.json')
    require(PARENTS and digest(raw) == PARENTS, 'Unexpected Summit optimizer manifest')
    return raw, blobs
