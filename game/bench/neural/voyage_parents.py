"""E1505. Only the four original Advance terminal lanes can start Voyage."""
from relay_parents import BASE, LANES, PROFILE, ROUNDS, canonical, digest, require
from sustained_fork import Continuation


ATTEMPT = 'attempt-930a70c4f035435a8532016cd8732f67'
SELECTION = 'c7a9903357433439e6348cb128539e9c2e63bf6b69652f5dc1b14393eaa43afa'
PLAN = 'b5e56d6640f79bba627a05ecb3d06e496e842478ff31c4ef52b4ee2952c1f3b9'
LAUNCH = 'a6158b0bd78931c3710196bf9ce67fa9d7e2da108774e643617bcb9503fecc62'
INPUTS = '1e24fc99df6fa08ee27bed071509774804c9b7bedf28aac82196388441b59eff'
MANIFEST = '11bac25b7aa2ca34676cc5f83d80672aaa9eebdb026cdc1e5a3ccc00df486071'
WORKER = 'e310e30ed00312bedadc3110fd779c4e5bbda9e8c0e7660d8bf1d418267c1b67'
REPORT = 'e903a61a5e69c701abb16749f8d695f1e8d5d86d03f9cae16cd5e5814d08edfb'
PARENTS = 'd19e365d1e90412f13b92e8541eab3e507124b52bf447c45d54ea64cb369185d'
ORIGINS = {
    'voyage-a': ('1b468ef5a2ed4e73f9693ea37121f35a37fc062ddc284d944177045a5823844a',
                 'fe951a9baa4bc8a4a84345fa1fd3475229b9c6e5fc16c7ec98942ba89d325976'),
    'voyage-b': ('960e4c8b853cf740916390380043482af41edd12e799eefe6788e167460384e6',
                 'eb306567791f365e44eb3790e39592f6f45e95c22d514b3f4eb30ecfa600c1b6'),
}


# Before a reviewed report exists, only synthetic CPU loads can run.
source = Continuation(plan=PLAN, launch=LAUNCH, inputs=INPUTS, manifest=MANIFEST,
                      worker=WORKER, report=REPORT or '0'*64, origins=ORIGINS)
decode, admit = source.decode, source.admit


def restore(model, opt, state, args, record):
    from voyage_registration import SEEDS
    source.restore(model, opt, state, args, record, SEEDS)


def lineage(course, job, lane):
    import advance_rule
    return source.lineage(course, advance_rule, job, lane)


def _terminal(attempt):
    from pathlib import Path
    from checkpoint_window import regular
    import advance_results
    import advance_rule
    attempt = Path(attempt)
    require(REPORT and REPORT == source.report and attempt.name == ATTEMPT
            and digest(regular(attempt/'selection.json').read_bytes()) == SELECTION,
            'Expected the reviewed Advance assignment and terminal report')
    return source.seal(attempt, advance_results, advance_rule, 'advance.verified.json')


def review(attempt):
    raw, _ = _terminal(attempt)
    return dict(REPORT=REPORT, PARENTS=digest(raw))


def seal(attempt):
    raw, blobs = _terminal(attempt)
    require(PARENTS and digest(raw) == PARENTS, 'Unexpected Voyage optimizer manifest')
    return raw, blobs
