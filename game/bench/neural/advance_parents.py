"""E1442. Continue the four audited ordinary Traverse optimizer histories."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation


ATTEMPT = 'attempt-63de1fe57b6046888c472dd59656da6c'
SELECTION = '6ea0bd9189b8296b5e8edb14a6f94c71ccc997f8b1c45e7d3fdaeca5f60c34aa'
PLAN = '5a69f5a184325c760d25891cc032d10571e8d60fe8e580b5c867b04fa5e2771b'
LAUNCH = 'ab8c7c7f4804b5960e687899cccbcd1be41d7b4107a958c69b7c396c57ae3b49'
INPUTS = '77cf647fccc7496660728736d57d4dca64cfbaec0bf2e1718620f399e3b9a171'
MANIFEST = '63c70e3be525601ab5438641f44f53f3742b671206a62b0b20f9900872512146'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = '8fdc89aed92eedac449dfc4f864cfc032165089c28955afca97535da03f29f2d'
PARENTS = '11bac25b7aa2ca34676cc5f83d80672aaa9eebdb026cdc1e5a3ccc00df486071'
ORIGINS = {
    'advance-a': ('0beabd60c38adc3d9bf7363001f6b34cccd8a39fcc9679545a0956d8c7a81377',
                  '029e72417c8b97a1095061d9224f0f4799305bbd47812a355ab47fae3d2e4779'),
    'advance-b': ('53da9bd660a652b9e29acb150817568c6d1d60cfe7e137987ede4c3aba494bae',
                  '63ad583e4d543f8eee3bfbb5063342bd571609744ba2e97716df74a1e1224cff'),
}


source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST,
                      worker=WORKER, report=REPORT, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from advance_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import traverse_rule
    return source.lineage(course, traverse_rule, job, lane)


def _terminal(attempt):
    """Both planning waves reuse the job names. Accept only the ordinary run."""
    from pathlib import Path
    from checkpoint_window import regular
    import traverse_results
    import traverse_rule
    attempt = Path(attempt)
    require(REPORT == source.report and attempt.name == ATTEMPT
            and digest(regular(attempt/'selection.json').read_bytes()) == SELECTION,
            'Unexpected Traverse assignment or terminal report')
    return source.seal(attempt, traverse_results, traverse_rule, 'traverse.verified.json')


def review(attempt):
    raw, _ = _terminal(attempt)
    return dict(REPORT=REPORT, PARENTS=digest(raw))


def seal(attempt):
    raw, blobs = _terminal(attempt)
    require(digest(raw) == PARENTS, 'Unexpected Advance optimizer manifest')
    return raw, blobs
