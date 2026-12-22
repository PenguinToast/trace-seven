"""Summarize E1463 by seat with a paired, edition-stratified deck bootstrap."""
import json
from pathlib import Path
import sys
import shutil
import subprocess
from tempfile import TemporaryDirectory

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from catalog_scaling import run, duel, AGES, ORIGINS, require, game, field, transfer


def exposure(bun, latest):
    """Count copies and identities beyond the frozen training vocabulary."""
    doc = json.loads(subprocess.check_output([*game.command(bun, latest), '--catalog'], timeout=90))
    base = {c['id'] for c in doc['cards'][:transfer.ORIGINAL]}
    novel = set(doc['historical'] + doc['reboot'])
    require(len(base) == 613 and len(novel) == 2040 and not base.intersection(novel),
            'Wrong vocabulary split')
    original = game.resolve(bun, latest, duel.requests())
    duel.verify_pairs(original, [])
    result = {}
    for group in duel.DECKS:
        result[group] = {}
        for seat in duel.SIDES:
            decks = [p[seat] for p, label in zip(original, duel.GROUPS, strict=True) if label == group]
            ids = {k for d in decks for k in [d['identity'], *d['cards']]}
            require(ids <= base | novel, 'Unknown registration')
            result[group][seat] = dict(
                ids=len(ids), new_ids=len(ids & novel),
                copies=sum(sum(d['cards'].values()) for d in decks),
                new_copies=sum(n for d in decks for k, n in d['cards'].items() if k in novel),
                new_identities=sum(d['identity'] in novel for d in decks))
    field.current(latest)
    return result


def coverage():
    with TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()/field.NEW
        require(field.stage(root, field.NEW) == field.EXPECTED[field.NEW], 'Changed game archive')
        return exposure(shutil.which('bun'), root)


def wins(rows, seat):
    """One Hard mirror and two versions of the same learner per opening."""
    require(set(rows) == set(ORIGINS) and seat in duel.SIDES, 'Wrong cohort')
    table = []
    for learner in ORIGINS:
        pair = rows[learner]
        require(set(pair) == set(AGES), 'Missing training stage')
        for block in pair.values():
            require(set(block) == {*duel.SIDES, duel.MIRROR}, 'Missing opponent')
            for field in block.values():
                duel.validate(field)
        mirror = pair[AGES[0]][duel.MIRROR]
        require(mirror == pair[AGES[1]][duel.MIRROR], 'Different control')
        arms = [mirror, *(pair[age][seat] for age in AGES)]
        table.append([[int(r['winner'] == seat) for r in arm] for arm in arms])
    return np.array(table).transpose(2, 0, 1)


def draws():
    rng = np.random.default_rng(1463)
    return {group: rng.choice(ids, (10000, len(ids)), replace=True)
            for group in duel.DECKS
            for ids in [np.flatnonzero(np.array(duel.GROUPS) == group)]}


def summarize(data):
    samples = draws()
    groups = np.array(duel.GROUPS)
    samples['expanded'] = np.concatenate([samples[k] for k in ('historical', 'reboot')], axis=1)
    samples['all'] = np.concatenate([samples[k] for k in duel.DECKS], axis=1)

    def report(label):
        ix = (groups != 'standard' if label == 'expanded' else
              np.ones(len(groups), dtype=bool) if label == 'all' else groups == label)
        block = data[ix]
        change = block[:, :, 2]-block[:, :, 1]
        hard_gap = data[:, :, 2]-data[:, :, 0]
        growth = data[:, :, 2]-data[:, :, 1]

        def delta(values):
            dist = values.mean(axis=1)[samples[label]].mean(axis=1)*100
            return [round(x, 2) for x in [values[ix].mean()*100, *np.quantile(dist, [.025, .975])]]

        return dict(n=change.size, hard_early_late=block.sum(axis=(0, 1)).tolist(),
                    gained=int((change > 0).sum()), lost=int((change < 0).sum()),
                    growth_pp=delta(growth), gap_pp=delta(hard_gap),
                    net_by_learner=change.sum(axis=0).tolist())

    return {label: report(label) for label in samples}


if __name__ == '__main__':
    results, steps = run(True)
    print(json.dumps(dict(outcomes=game.hash_json(results), steps=steps, coverage=coverage(),
                          seats={s: summarize(wins(results, s)) for s in duel.SIDES}),
                     allow_nan=False, sort_keys=True))
