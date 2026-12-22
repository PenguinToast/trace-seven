"""E1471. Resume E1465 after the single documented training cap.

Use --train once, --train --previous PIN for a later sealed restart,
--verify PIN for readback, and --follow or --read for the E1467 field.
The original incomplete directory stays untouched.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import catalog_rivals_score as score
from catalog_rivals import wide, _bind, game, regular, require, _claim

ROUND = 2
DEAL = 30
PARENT = '5f6a94757b6e0013184c9a2d2539fa725c2ae5b7477ed99ee719dac8eb3f79c5'
SETTINGS = '53b31307137050f0674fd680f834353197ed222c7f64f9425640a5a442f082f3'
FAILURE = '251ae38b8a04d82ec036b734e88c0c7a0d1b05a5c73dae42e532f4fca4f125c7'
ROOT = Path('.neural/catalog-retry-e1471')


def evidence():
    folder = wide.folder(ROUND)
    log = regular(Path('.neural/breadth-e1465b.err')).read_bytes()
    raw = regular(folder/'anchors.json').read_bytes()
    details = json.loads(raw)
    prior = json.loads(regular(wide.folder(ROUND-1)/'verified.json').read_bytes())
    require(sha256(raw).hexdigest() == SETTINGS and sha256(log).hexdigest() == FAILURE
            and set(folder.iterdir()) == {folder/'anchors.json'}
            and details['previous'] == prior['sha256'] == PARENT and details['start'] == prior['receipt']['adam'][1]
            and details['round'] == ROUND and details['label'] == wide.label(ROUND)
            and [v for v in log.splitlines() if v.startswith(b'error: Unfinished game ')]
            == [f'error: Unfinished game {wide.label(ROUND)}/{DEAL}'.encode()], 'Different failed attempt')
    return details


def software(bun):
    raw = regular(Path(__file__).absolute()).read_bytes().replace(b'\r\n', b'\n')
    return dict(wide.software(bun), retry_adapter=sha256(raw).hexdigest())


def folder(i):
    if i < ROUND:
        return wide.folder(i)
    return ROOT.with_name(f'{ROOT.name}-round-{i}')


def record(i, pairs, previous, before, excluded, source):
    original = {k:v for k,v in source.items() if k != 'retry_adapter'}
    expected = wide.record(i, pairs, previous, before, excluded, original)
    if i < ROUND:
        return expected
    if i == ROUND:
        require(expected == evidence() and pairs[DEAL]['seed'] == f'{wide.label(ROUND)}/{DEAL}',
                'Retry changed the original deal or optimizer')
    return dict(expected, software=source, cap_log=FAILURE, retry=DEAL if i == ROUND else None)


def collect(*args, label, retry, **kwargs):
    require(retry is None and label in [wide.label(i) for i in range(ROUND, wide.COUNT)],
            'Unexpected rollout or repeated retry')
    return game.batch.collect(*args, label=label, retry=DEAL if label == wide.label(ROUND) else None, **kwargs)


# The E1243 retry uses the original chances and only changes the two sampling
# streams at the specified deal. The complete 102-game batch must pass replay.
play = _bind(game.play, batch=SimpleNamespace(collect=collect))
session = SimpleNamespace(store=game.store, play=play, hash_json=game.hash_json, check_rules=game.check_rules)
prior = SimpleNamespace(verify=wide.prior.verify, run=_bind(wide.prior.run, game=session))
recover = _bind(wide.recover, record=record, folder=folder)
train = _bind(wide.run, prior=prior, folder=folder, record=record, recover=recover, software=software)


def report(follow):
    # Read the original two seals and the full replacement suffix. Keep
    # the same baseline, controls, model identities and evaluator code.
    study = score.study
    arm = SimpleNamespace(**(vars(wide) | dict(folder=folder, recover=recover, software=software)))
    field = SimpleNamespace(run=_bind(study.run, wide=arm), summary=study.summary)
    read = _bind(score.score, ready=_bind(score.ready, wide=arm),
                 endpoints=_bind(score.endpoints, wide=arm), study=field)
    result = read(follow, False)
    result['failed_collection'] = dict(training_round=ROUND, deal=DEAL, seconds_lower_bound=331.94,
                                       step_limit=24000, log=FAILURE)
    return result


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--train', action='store_true')
    mode.add_argument('--verify')
    mode.add_argument('--follow', action='store_true')
    mode.add_argument('--read', action='store_true')
    cli.add_argument('--previous')
    args = cli.parse_args()
    evidence()
    require(not args.previous or args.train, 'Only training can resume')
    if args.follow or args.read:
        with _claim(score.study.ROOT/'follower'):
            if args.follow:
                print('Waiting for verified E1471 and E1466 endpoints', flush=True)
            print(json.dumps(report(args.follow), sort_keys=True, allow_nan=False))
    else:
        start = (args.previous or PARENT) if args.train else None
        train(args.check, args.train, start, args.verify)
