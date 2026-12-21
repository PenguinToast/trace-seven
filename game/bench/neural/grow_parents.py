"""E1201. Continue all four Sustain optimizers at their original rates."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = '7a2309354c7111093e8ab460770eebd5cd023cf342fdd9422909facd3dd59dfb'
LAUNCH = 'b5fce631bb810e76dcbc350856ed1ba0affb67d6640dfc4c784ad56488b557b6'
INPUTS = '97992327e8da14397c609fc7e009a9285c6cbb2d5e4c21fe795be0f57fb483c8'
MANIFEST = 'e8d45d4333b7e5c4a056025a2c750b59e92438d46710bc76a189ddbf0e7073fe'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = '3bc90edfac338a3880ebf11fb90eb0b34859d29d73e595e7f3d8a08915c57fb7'
PARENTS = 'f38a821c7229c5cbb269fa1ff539c0ae2866ea097424825ed742dd38a205c5aa'
# Signed E1148 assignments in device and lane order. Endpoint bytes and
# cumulative AdamW steps come from the terminal report and both archives.
ORIGINS = {
    'grow-a': ('1517c9c3b2c105eaadb82ebdf27171f31b0bc5b51dab2df3ce9378d99cbc9d40',
               'c01a2813ed769ba72f5fc548dd30746f33268f7ea8c07d76ece87d32e317274f'),
    'grow-b': ('86bb0c06c637d6bd6579487c30ecf17e5143b6686b745435c874058384d7b6d7',
               '8485e81862967e021787e1a3360dedd2200f63d6ada72d5eab5c1b2848eb33ca'),
}

source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                      report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from grow_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import sustain_rule
    return source.lineage(course, sustain_rule, job, lane)


def seal(attempt):
    import sustain_results
    import sustain_rule
    require(source.report == REPORT, 'Expected the verified E1148 terminal report')
    raw, blobs = source.seal(attempt, sustain_results, sustain_rule, 'sustain.verified.json')
    require(digest(raw) == PARENTS, 'Unexpected Grow optimizer manifest')
    return raw, blobs


def review(attempt):
    """Verify the full operator handoff without staging or loading weights."""
    raw, _ = seal(attempt)
    return dict(REPORT=REPORT, PARENTS=digest(raw))
