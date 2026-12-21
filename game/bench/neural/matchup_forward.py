"""E1156. Prospective-weight readback on E1115 training games.

The E1154 table existed before this comparison. Score only the two
ordinary learners for the primary diagnostic. The matched clock arms
share chance seeds and appear separately. No evaluation scores enter
the weights, the decision, or any training target.
"""
import argparse
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import age_registration as schedule
import age_results as age
from checkpoint_window import regular
from matchup_weights import (BLOCK, ORDINARY, ROUNDS, VERSION, check, check_source,
                             digest, estimate, replication, target)
import matchup_weights
import published_window

PIN = '88d45e866c252341cc612227fdf0847783dc0d34128b35eff6d0525f860a1244'
ROOT = Path('.neural/weights-e1154')
ATTEMPT = age.plan.TARGET/'attempt-285881b847ed40ecae8390f650c23caa'


def design():
    check_source()
    raw = regular(ROOT/'design.json').read_bytes()
    check(digest(raw) == PIN, 'Changed weighting protocol')
    spec = json.loads(raw)
    table = regular(ROOT/'game.f32').read_bytes()
    check(digest(table) == spec['design']['sha256'] and spec['version'] == VERSION
          and spec['source'] == replication.source_hash(matchup_weights)
          and spec['target'] == schedule.TABLE and (spec['start'], spec['rounds']) == (schedule.START, ROUNDS),
          'Changed E1154 weights or learner')
    weights = np.frombuffer(table, dtype='<f4').reshape(ROUNDS, 432)
    raw = schedule.table()
    target(raw)
    return weights, json.loads(raw)


def row(files, window, job, device, lane, iteration, pairs):
    stem = f'lane{lane}/{iteration:04d}'
    raw = files[stem+'.ready.json']
    marker = json.loads(raw)
    check(window['markers'][stem] == digest(raw) and all(
        digest(files[stem+s]) == marker['files'][s] for s in ('.json', '.audit.json')),
        'Changed self-play marker or actions')
    proof = marker['age']
    age.age_gate.verify(proof, device, iteration, False, slot=lane, log=marker['log'])
    cfg = json.loads(files[stem+'.json'])
    audit = json.loads(files[stem+'.audit.json'])
    games = audit['checked']
    check(cfg['pairs'] == pairs and cfg['games'] == 432 and cfg['mode'] == 'policy'
          and cfg['seed'] == f'{job}-0/{iteration}/0' and audit['streamed'] is True
          and len(games) == 432 and all(g['deal'] == i and g['winner'] in ('corp', 'runner')
                                        for i, g in enumerate(games)), 'Changed ordered registrations or outcomes')
    return [g['winner'] == 'corp' for g in games[:ORDINARY]], proof['counts']


def summarize(weights, losses, counts):
    """Count weights at game level and audit voluntary decision exposure separately."""
    check(losses.shape == (2, ROUNDS, ORDINARY) and counts.shape == (2, ROUNDS, 432)
          and counts.dtype.kind in 'iu' and (counts >= 0).all() and counts.sum() > 0, 'Bad choice counts')
    result = estimate(weights, losses.reshape(2, BLOCK))
    w = weights.astype(float)
    total = int(counts.sum())
    mass = float((counts*w).sum())
    result.update(games=2*BLOCK, decisions=total, mean_choice_weight=mass/total,
                  choice_efficiency=mass**2/(total*float((counts*w*w).sum())))
    return result


def run():
    weights, doc = design()
    terminal = regular(ATTEMPT/'age.verified.json').read_bytes()
    sealed = json.loads(terminal)
    check(sealed == json.loads(json.dumps(age.report(ATTEMPT), allow_nan=False))
          and sealed['games'] == 69120 and len(sealed['devices']) == 2, 'Incomplete E1115 sign-off')
    data = {key: [] for key in ('ordinary', 'clock')}
    receipts = {}
    for device, job in enumerate(age.plan.jobs()):
        name = job['name']
        files, window, sha = published_window.read(ATTEMPT, job)
        check(window['terminal'] is True and window['count'] == 2*ROUNDS
              and name == tuple(schedule.SEEDS)[device] and sealed['devices'][device]['archive'] == sha,
              'Wrong E1115 publication')
        receipts[name] = sha
        for lane in range(2):
            arm = 'clock' if lane == schedule.TREATMENT[name] else 'ordinary'
            entries = []
            for t, pair_ids in enumerate(doc['registrations']):
                pairs = [[doc['decks'][c], doc['decks'][r]] for c, r in pair_ids]
                entries.append(row(files, window, name, device, lane, t, pairs))
            data[arm].append(list(zip(*entries, strict=True)))
        del files
    return dict(design=PIN, terminal=digest(terminal), archives=receipts,
                **{arm: summarize(weights, *(np.array(x) for x in zip(*grids, strict=True)))
                   for arm, grids in data.items()})


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    print(json.dumps(run(), allow_nan=False, sort_keys=True))
