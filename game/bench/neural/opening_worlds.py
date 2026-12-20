"""E614. Recover postgame hidden labels from the four E542 opening schedules.

Run from game/ with Bun on PATH. Use 'collect FOLDER' once then 'fit FOLDER'
and 'score FOLDER'. Scoring never reconstructs or changes any games.
Lane 0 fits, lane 1 measures, always on independently dealt games. Keeping
one model per E475 parent also lets us measure transfer between actors.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import controls
from dual_report import digest, require
import opening_tapes as tapes

SCRIPT = HERE / 'offline/openingWorlds.ts'
OLD = Path('.neural/pair-belief-a/scratch.json')
OLD_SHA = '3797a69a7988685452020bb3b9859c368ec1bd815c261d97d83f94d3857be24b'


def source():
    return dict(reference=controls.reference_hash(), bun=subprocess.check_output(
        ['bun', '--version'], text=True).strip(), collector=digest(SCRIPT.read_bytes().replace(b'\r\n', b'\n')))


def identify(arm, lane, spec, ordinary):
    require(len(ordinary) == len(set(ordinary)) == 430, 'Expected every ordinary game')
    return dict(version=2, teacher_free=True, seed=spec['seed'], games=len(ordinary), proposals=8,
                checkpoint=tapes.span_plan.PARENTS['span-'+arm], tape=tapes.MARKERS[arm, lane])


def collect(folder, arm, lane):
    path = folder / f'{arm}{lane}.jsonl'
    start = source()
    with TemporaryDirectory(dir=folder) as tmp:
        tape, ordinary = tapes.stage(arm, lane, tmp)
        spec = json.loads(tape.read_bytes())
        stats = json.loads(subprocess.check_output(['bun', SCRIPT, tape.with_suffix(''), path]))
        require(stats['steps'] == sum(r['steps'] for r in json.loads(tape.with_suffix(
            '.audit.json').read_bytes())['checked'] if r['deal'] in ordinary), 'Missing replay')
    identity = identify(arm, lane, spec, ordinary)
    require(start == source() and stats['games'] == identity['games'] and stats['proposals'] == 8
            and stats['observations'] > 0, 'Inconsistent replay inputs')
    with path.open('rb') as f:
        sha = hashlib.file_digest(f, 'sha256').hexdigest()
    row = {**start, **identity, **stats, 'digest': sha}
    with Path(str(path)+'.manifest.json').open('x') as stream:
        json.dump(row, stream, indent=2)
    print(arm, lane, stats, sha, flush=True)


def load(folder, arm, lane):
    from generative import load_data
    path, ordinary = tapes.load(arm, lane)
    identity = identify(arm, lane, json.loads(path.read_bytes()), ordinary)
    rows, info = load_data(folder / f'{arm}{lane}.jsonl')
    require(identity.items() <= info.items() and not info['inconsistent']
            and {r.game for r in rows} == {f"{info['seed']}/{i}" for i in ordinary},
            'Incorrect ancestry, missing games or conflicting labels')
    return rows, info


def fit(folder):
    import torch
    from generative import check_split
    import pair_belief
    torch.set_num_threads(1)
    raw = OLD.read_bytes()
    require(digest(raw) == OLD_SHA, 'Changed historical Scratch reference')
    old = json.loads(raw)
    models = {}
    for arm in 'ab':
        rows, training = load(folder, arm, 0)
        valid, validation = load(folder, arm, 1)
        check_split(training, validation)
        require(all(training[k] == validation[k] for k in ('collector', 'reference', 'bun'))
                and not {r.game for r in rows}.intersection(r.game for r in valid),
                'Mismatched sampler or repeated game')
        models[arm] = pair_belief.fit(rows, dict(old, training=training, validation=validation))
        with (folder/f'{arm}.json').open('x') as f:
            json.dump(models[arm], f, allow_nan=False, separators=(',', ':'))
        del rows, valid
    return models


def score(folder):
    import torch
    from generative import Generative
    from pair_belief import evaluate
    torch.set_num_threads(1)
    old = OLD.read_bytes()
    require(digest(old) == OLD_SHA, 'Changed historical Scratch reference')
    models = {}
    pins = {}
    for arm in 'ab':
        blob = (folder/f'{arm}.json').read_bytes()
        pins[arm] = digest(blob)
        model = json.loads(blob)
        require(model['training'] == load(folder, arm, 0)[1]
                and model['validation'] == load(folder, arm, 1)[1]
                and model['draws'] == 2 and model['objective'] == 'marginal_card_agenda',
                'Changed fit, games or sampling protocol')
        models[arm] = Generative.restore(model)
    historical = Generative.restore(json.loads(old))
    result = dict(models=pins, historical=OLD_SHA, scores={})
    for arm, other in (('a', 'b'), ('b', 'a')):
        rows, _ = load(folder, arm, 1)
        # Uniform, an alternative fit and the matching fit share every proposed world.
        # Evaluate the old agent and the other contemporary parent separately.
        result['scores'][arm] = {name: evaluate(control, models[arm], rows)
                                 for name, control in [('old', historical), ('other', models[other])]}
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('collect', 'fit', 'score'))
    parser.add_argument('folder', type=Path)
    args = parser.parse_args()
    if args.action == 'collect':
        args.folder.mkdir()
        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(lambda k: collect(args.folder, *k), tapes.MARKERS))
    elif args.action == 'fit':
        fit(args.folder)
    else:
        print(json.dumps(score(args.folder), allow_nan=False))
