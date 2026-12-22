"""E1239. Continue all four Grow optimizers at their original rates."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = '490703cff146879617af285e7d2a7474739df28602591bfa3e98d1c205b46550'
LAUNCH = '36cec8efe6bf52fc3c3b9313440adba97700fd63b273611b4cdcd71b0ccc8dd9'
INPUTS = 'b09c291f9aa4c11669e1ee4c393cb604f28ef70704f8a6f85255b7fc2ca27300'
MANIFEST = 'f38a821c7229c5cbb269fa1ff539c0ae2866ea097424825ed742dd38a205c5aa'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = 'ed47764421341a82d6ce62c813fd3278e38e634f1b12c802ca194d87b55f835c'
PARENTS = '538ebdb37f64fffdcd36d055d7ae286a4897ca35626923cce6170986c85b2271'
# Signed E1201 assignments in device and lane order. Endpoint bytes and
# cumulative AdamW steps come from the terminal report and both archives.
ORIGINS = {
    'reach-a': ('16d07f321bed6a05425c6001d2bb9f1716389bc16a5a95a78dc5297d4b7bb82b',
                '23971f67594470ff8422c76263f95795a56ca76b94e8cd8d4aa70bd9e58a3067'),
    'reach-b': ('2957391a6bb826dfc7224859b09e0bc7ab4070c03a5a4555be3898744a28ffb9',
                'a77bab320b487976ca30e41cb626abcad6c4a3fd31981f7f494fb96c0266ef22'),
}

source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                      report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from reach_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import grow_rule
    return source.lineage(course, grow_rule, job, lane)


def seal(attempt):
    import grow_results
    import grow_rule
    require(source.report == REPORT, 'Expected the verified E1201 terminal report')
    raw, blobs = source.seal(attempt, grow_results, grow_rule, 'grow.verified.json')
    require(digest(raw) == PARENTS, 'Unexpected Reach optimizer manifest')
    return raw, blobs


def review(attempt):
    """Verify the full operator handoff without staging or loading weights."""
    raw, _ = seal(attempt)
    return dict(REPORT=REPORT, PARENTS=digest(raw))
