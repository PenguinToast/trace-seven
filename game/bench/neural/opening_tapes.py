"""E610. Extract or recheck the four initial Scratch self-play tapes of E542.

From game/ run python -IB bench/neural/opening_tapes.py --extract once.
Later omit --extract. Sparse backups may advance, but each original receipt
below must survive unchanged. No checkpoint or evaluation game is extracted.
"""
import argparse
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require
import matched_play
import span_plan
import span_rate
import span_results


ROOT = Path('.neural/step-e610/opening')
SUFFIXES = ('.json', '.audit.json', '.choices.json', '.ready.json')
# E542 archive 11 on each device. These exact marker bytes bind the parent,
# deal order, accepted moves, streamed TypeScript receipts and both PPO passes.
MARKERS = {
    ('a', 0): '1bfc086c86f8b2b66006f1da34ad29145029eecfa0edff8432f82efcef1aa5ac',
    ('a', 1): '4be8c68f94a692d94b08d1249c4c262d8e8cc836b6c7d78f11f9fdd6028cd8e7',
    ('b', 0): '37d0793149895689816108f410560cf36c517f4e1fd5027ec8ae95ff2dd11f63',
    ('b', 1): '3676fa2b7de374238ede80502daf1f62f77ca9aadb209246dacc3ac7fd54b3fa',
}


def ordinary_ids(pairs):
    """Replay every deal but never let scripted lesson openings into the fit."""
    games = []
    for i, pair in enumerate(pairs):
        corp, runner = pair
        fmt = corp['format']
        require((corp['side'], runner['side']) == ('corp', 'runner')
                and runner['format'] == fmt, 'Unpaired registration')
        if fmt in ('standard', 'open'):
            require(all('plan' not in deck for deck in pair), 'Unexpected scripted game')
            games.append(i)
        else:
            require(fmt in ('starter', 'boosted') and all('plan' in deck for deck in pair),
                    'Unknown lesson')
    return tuple(games)


def verify(arm, lane, parts, scheduled=None):
    job = 'span-'+arm
    label = f'{job}-{lane}'
    key = f'lane{lane}'
    stem = key+'/0000'
    marker = parts['.ready.json']
    require(digest(marker) == MARKERS[arm, lane], 'Wrong opening receipt')
    row = json.loads(marker)
    identity = row['identity']
    seed = span_plan.SEEDS[job][lane]
    expected = span_rate.assignment(seed, key, span_plan.WORKLOADS[label])
    require(expected['parent']['checkpoint'] == identity['initial'] == span_plan.PARENTS[job]
            and identity['workload'] == expected['workload']
            and row['log'][-1]['warm_rate'] == expected and row['log'][2]['iteration'] == 0
            and '--bf16' in identity['args'] and '--cuda-graphs' in identity['args'],
            'Wrong E475 parent, stream or behavior')
    spec = json.loads(parts['.json'])
    matched_play.recovered({stem+k: v for k, v in parts.items()}, stem,
                           spec if scheduled is None else scheduled)
    require(spec['seed'] == label+'/0/0' and spec['current_links'] and spec['forced_passes']
            and spec['games'] == len(spec['pairs']) == 432 and row['log'][0]['replayed'] == [],
            'Unexpected opening, profile or replacement')
    games = ordinary_ids(spec['pairs'])
    require(len(games) == 430, 'Missing ordinary games')
    return games


def _read(arm, lane):
    require(type(lane) is int and (arm, lane) in MARKERS, 'Unknown opening')
    path = ROOT/arm/f'{lane}.json'
    parts = {s: path.with_suffix(s).read_bytes() for s in SUFFIXES}
    return path, parts, verify(arm, lane, parts)


def load(arm, lane):
    """Return a replay path and the ordinary deal indices. No campaign reads."""
    path, _, games = _read(arm, lane)
    return path, games


def _write(folder, lane, parts):
    path = folder/f'{lane}.json'
    folder.mkdir(parents=True, exist_ok=True)
    for suffix in SUFFIXES:
        with path.with_suffix(suffix).open('xb') as stream:
            stream.write(parts[suffix])
    return path


def stage(arm, lane, folder):
    """Make an exclusive copy of the verified bytes for native_replay.replay."""
    _, parts, games = _read(arm, lane)
    return _write(Path(folder), lane, parts), games


def extract():
    import curve_results
    import heads_replicates
    import published_window

    require(not ROOT.exists(), 'Opening tapes already extracted')
    study = span_results.protocol()
    attempt, = span_plan.TARGET.glob('attempt-*')
    jobs, _ = heads_replicates.plan(attempt.parent, study=study)
    ROOT.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=ROOT.parent) as temp:
        for job in jobs:
            name = job['name']
            arm = name[-1]
            files, manifest, sha = published_window.read(attempt, job)
            require(manifest['count'] >= 2 and manifest['initial'] == span_plan.PARENTS[name],
                    'Missing E475 parent or first round')
            for lane in (0, 1):
                stem = f'lane{lane}/0000'
                parts = {s: files[stem+s] for s in SUFFIXES}
                require(manifest['markers'][stem] == MARKERS[arm, lane], 'Changed publication')
                schedule = curve_results.schedule(files[f'lane{lane}-workload.json'],
                                                  f'{name}-{lane}', span_plan, study)
                verify(arm, lane, parts, schedule[0])
                del schedule
                _write(Path(temp)/'opening'/arm, lane, parts)
            print(name, sha)
            del files
        (Path(temp)/'opening').rename(ROOT)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--extract', action='store_true')
    if p.parse_args().extract:
        extract()
    for (arm, lane), marker in MARKERS.items():
        path, ordinary = load(arm, lane)
        print(path, marker, len(ordinary))
