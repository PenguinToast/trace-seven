"""E1343. Carry the four Summit optimizer histories forward in device and lane order."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation


ATTEMPT = 'attempt-0d512518df674c38b8f286a558c5c223'
SELECTION = 'e24d58f335a291466ea44279e2b061c47d67fa9acce4a245e2a8cabb5ed83114'
PLAN = 'bdd86607aaf68130d2de59c778256d873f76561d964306469fea89de0d709ee5'
LAUNCH = '4704bad44aa339cd8378109c818bc408f0a6d22121f69edcf30cbfda50c5d1c9'
INPUTS = '391e4213eb6a488068241504e5c0108f736528446f49c1ef6df573a93c21c0c1'
MANIFEST = 'a2c6bb5d8c008449a9ea451f1b7fae614038f07b1cea50b14db314dabe113097'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
# Fill these only after checking the complete E1293 report and both terminal archives.
REPORT = 'da7c2729a36690ec56c7644e655811e774dee7e3cc7ff6a0ed927a4c3e03e890'
PARENTS = '63c70e3be525601ab5438641f44f53f3742b671206a62b0b20f9900872512146'
ORIGINS = {
    'traverse-a': ('73863c7b345d96af7cf274d721b79ca745fc020318f6e8d27b583e0c4c03f09b',
                   'f1af05682b002fbb1bdbe208acab071b1f07bec6868790ac5c6db5633a047565'),
    'traverse-b': ('f5b41266a92bcb9ab049a8d9fc88f56fc0b718a155ada5fe7a99a2ea375ad2fe',
                   'f0e862e128aa4928797938c19229b1f5418b15627f70e20a8a445bd5b7bdfa6b'),
}


def _continuation(report):
    return Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST,
                        worker=WORKER, report=report, origins=ORIGINS)


source = _continuation(REPORT) if REPORT else None


def _verified():
    require(REPORT and source is not None and source.report == REPORT,
            'Expected the verified E1293 terminal report')
    return source


def decode(raw, trusted_sha256):
    return _verified().decode(raw, trusted_sha256)


def admit(parent, job, lane, payload):
    return _verified().admit(parent, job, lane, payload)


def restore(model, opt, state, args, record):
    from traverse_registration import SEEDS
    _verified().restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import summit_rule
    return _verified().lineage(course, summit_rule, job, lane)


def _terminal(attempt):
    from pathlib import Path
    from checkpoint_window import regular
    verified = _verified()
    attempt = Path(attempt)
    require(attempt.name == ATTEMPT and digest(regular(attempt/'selection.json').read_bytes()) == SELECTION,
            'Unexpected Summit assignment')
    import summit_results
    import summit_rule
    return verified.seal(attempt, summit_results, summit_rule, 'summit.verified.json')


def review(attempt):
    """Obtain a candidate optimizer digest only from the reviewed terminal evidence."""
    raw, _ = _terminal(attempt)
    return dict(REPORT=REPORT, PARENTS=digest(raw))


def seal(attempt):
    require(PARENTS, 'Expected the verified Traverse optimizer manifest')
    raw, blobs = _terminal(attempt)
    require(PARENTS and digest(raw) == PARENTS, 'Unexpected Traverse optimizer manifest')
    return raw, blobs
