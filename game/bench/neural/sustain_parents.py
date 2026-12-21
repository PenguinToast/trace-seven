"""E1148. Continue the four E1100 endpoints in their original lanes."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation

PLAN = 'a65f115f465b36ad124e2a6718f0cdada398fef14b7c7f1b417487bc06e5edc6'
LAUNCH = 'cbae0dfb3d256cf90ee5d7a536973dbfcb726d09cf8c724ad61c0d22842d2c2f'
INPUTS = '3bf810bf80a4b5150c7a0dd5bef5536258d93f4868e179409dc7243eb7afb013'
MANIFEST = '1b29fd4f8158070d0f6d0e078bc8adf0515a1cdaea72ab8bcba1066f2f466d34'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = 'dab24697d825e3fa2573a494052a2d3ce3aac8054ecf05c02de706abb5ca4d61'
# E1100 starting assignments from its sealed input. Endpoint digests and
# cumulative ages are committed separately by the reviewed terminal report.
ORIGINS = {
    'sustain-a': ('687ad1887d3b65815c178fc4a77485f3125b83fa66618da9b110b53dc0d47243',
                  '3085df267db79bd9d9ff7534f59f9837903c9599a4668c73c4d3d0c9f08ce6cb'),
    'sustain-b': ('1ef6ad09328d0cabd34158c9b6e46d4e8d45ce030c7abda0788a4befc9d3a137',
                  'cd17dda7a0e7574133a6dd21fb239f0a5ba5d2e72603dd6bfcb05ab5cea47c61'),
}


def _continuation(report):
    return Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST, worker=WORKER,
                        report=report, origins=ORIGINS)


source = _continuation(REPORT) if REPORT else None


def _verified():
    require(source is not None and source.report == REPORT, 'Expected the verified E1100 terminal report')
    return source


def decode(raw, trusted_sha256):
    return _verified().decode(raw, trusted_sha256)


def admit(parent, job, lane, payload):
    return _verified().admit(parent, job, lane, payload)


def restore(model, opt, state, args, record):
    from sustain_registration import SEEDS
    _verified().restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import sweep_rule
    return _verified().lineage(course, sweep_rule, job, lane)


def _seal(attempt, fork):
    import sweep_results
    import sweep_rule
    return fork.seal(attempt, sweep_results, sweep_rule, 'sweep.verified.json')


def seal(attempt):
    return _seal(attempt, _verified())


def review(attempt):
    """Operator only. Rebuild both proposed pins without admitting or staging any weights."""
    from pathlib import Path
    from checkpoint_window import regular
    report = digest(regular(Path(attempt)/'sweep.verified.json').read_bytes())
    raw, _ = _seal(attempt, _continuation(report))
    return dict(REPORT=report, PARENTS=digest(raw))
