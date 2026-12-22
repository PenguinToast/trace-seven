"""E1466. Match E1465's training budget with 613-print ordinary registrations.

Use catalog_classic.py --check and --train under the E1465 operator settings.
Use --verify SHA256 or --train --previous SHA256 for a completed generation.
This study reserves absolute registration rounds 4512 and 4513.
"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import random
import sys
from types import SimpleNamespace

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import advance_registration
import catalog_breadth as wide
from catalog_breadth import _bind, game, duel, field, regular, require, transfer
import fresh_registration

ROOT = Path('.neural/catalog-classic-e1466')
FIRST = 4512
TABLE = '6fffc353473a7bcc4d7281af7e0191778e89aded8ab0f982bb2f859a153490a0'
SCHEDULE = 'eda91306c9ea3fe7aae28b853362b09964cdb6ec9b68774d7cbd056e190465a9'


def split(raw, excluded):
    """Rotate fresh ordinary deals and match both E1465 lesson slots by seed."""
    data = json.loads(raw)
    # Match the game resolver. Never retain the preset's coaching prose.
    for deck in data['decks']:
        deck.pop('plan', None)
    pools = dict(standard=[], open=[])
    lessons = []
    seen = set()
    for row in data['registrations']:
        require(len(row) == 432, 'Short registration row')
        pairs = [dict(corp=data['decks'][c], runner=data['decks'][r]) for c, r in row]
        require([p['corp']['format'] for p in pairs[-2:]] == ['starter', 'boosted']
                and (not lessons or pairs[-2:] == lessons), 'Different common lessons')
        lessons = pairs[-2:]
        for p in pairs[:-2]:
            key = frozenset(duel.lists([p]))
            require(key not in seen and p['corp']['format'] == p['runner']['format'], 'Repeated or mixed pair')
            seen.add(key)
            if key.isdisjoint(excluded):
                pools[p['corp']['format']].append(p)
    require(len(seen) == 860 and (len(pools['standard']), len(pools['open'])) == (292, 520)
            and duel.lists(lessons).isdisjoint(excluded), 'Changed overlap or format balance')
    rng = random.Random(1466001)
    for pool in pools.values():
        rng.shuffle(pool)
    rounds = []
    for r in range(wide.COUNT):
        ordinary = [pools['standard' if j < 36+r%2 else 'open'].pop() for j in range(100)]
        rng.shuffle(ordinary)
        rounds.append([dict(p, seed=f'{wide.label(r)}/{i}') for i, p in enumerate(lessons+ordinary)])
    return rounds


def software(bun):
    files = ('catalog_classic.py', 'fresh_registration.py', 'advance_registration.py',
             'offline/diverse_rotation.ts', 'offline/after_rotation.ts')
    hashes = {f: sha256(regular(HERE/f).read_bytes().replace(b'\r\n', b'\n')).hexdigest() for f in files}
    return dict(wide.software(bun), ordinary=game.hash_json(hashes))


def prepare(bun, latest, models):
    field.current(latest)
    require(FIRST == advance_registration.START + advance_registration.ROUNDS, 'Changed reservation')
    raw = fresh_registration.table(FIRST, 2)
    require(sha256(raw).hexdigest() == TABLE, 'Changed ordinary stream')
    holdout = game.resolve(bun, latest, duel.requests())
    held = duel.lists(holdout)
    rounds = split(raw, held)
    duel.verify_pairs(holdout, rounds)
    require(game.hash_json(sorted(held)) == wide.prior.RESERVED, 'Different exclusion set')
    doc, _, net, opt = models
    ids = {name: i for i, name in enumerate(net.spec['cardIds'], 1)}
    registered = {ids[k] for row in rounds for p in row for s in duel.SIDES
                  for k in (p[s]['identity'], *p[s]['cards'])}
    require(registered == set(range(1, transfer.ORIGINAL+1)) and len(doc['cards']) == len(ids) == 2653
            and net._expanded_next == (0, wide.START, None) and opt.param_groups[0]['lr'] == .000003
            and (wide.prior.VISIT, wide.prior.MIX) == (4, .25), 'Different optimizer, vocabulary or sampler')
    require(game.hash_json(rounds) == SCHEDULE, 'Changed control schedule')
    for row in rounds:
        require(game.resolve(bun, latest, row) == row, 'Invalid ordinary registration')
    return rounds, registered, wide.prior.RESERVED


def train_sample(doc, parent, net, opt, results, trainees, *, formats, seed, entropy, visits):
    """E1171 credit and PPO with the opposite invariant for new print parameters."""
    import native
    from learning import epoch
    require(len(results) == 102 and len(trainees) == 204 and formats == ('historical', 'reboot')
            and len(doc['cards']) == 2653 and visits is not None, 'Wrong control workload')
    seqs, _, trace, behavior, count, _ = native._prepare_credit(results, trainees, len(results), False, None)
    steps = sum(len(s.rows) for s in seqs)
    for seq in seqs:
        for row in seq.rows:
            end = 52+32*int(row[0])
            require(row[52:end:32].max() <= transfer.ORIGINAL and
                    row[end:-int(row[0]):36].max() <= transfer.ORIGINAL, 'New print in control')

    def untouched():
        return not torch.count_nonzero(net.design.weight[transfer.ORIGINAL+1:]).item() and not \
            torch.count_nonzero(net.text.weight[:, parent.text.in_features:]).item()

    start = int(opt.state[net.design.weight]['step'])
    require(untouched(), 'Wrong control ancestry')
    args = SimpleNamespace(length=16, batch=128, entropy=entropy, kl_penalty=0., belief_mode='none',
                           policy_logits=visits.prepare(seqs))
    rng = random.Random(seed)
    rows = []
    for update in (False, True, True):
        metrics = epoch(net, opt if update else None, seqs, args, rng, rl=True)
        require(metrics['choices'] == count and metrics['steps'] == steps and
                all(np.isfinite(v) for v in metrics.values()), 'Incomplete or nonfinite epoch')
        if not update:
            require(abs(metrics['behavior_kl']) <= 1e-6 and metrics['clip_fraction'] == 0.,
                    'Changed pre-update action probabilities')
        rows.append(metrics)
    end = int(opt.state[net.design.weight]['step'])
    require(start < end and untouched() and all(torch.isfinite(p).all() for p in net.parameters()),
            'Invalid control or new print update')
    return dict(games=results, trace=trace.hexdigest(), behavior=behavior.hexdigest(), epochs=rows,
                adam=[start, end], columns=0, designs={k: dict(observed=0, updated=0) for k in formats})


def record(i, pairs, previous, before, excluded, source):
    settings = wide.record(i, pairs, previous, before, excluded, source)
    return dict(settings, study='E1466', course=TABLE, ordinary=SCHEDULE)


# Reuse the release, serializer, publication guard and independent replay.
# Never mutate the live E1465 module or its software fingerprints.
folder = _bind(wide.folder, ROOT=ROOT)
recover = _bind(wide.recover, record=record, folder=folder)
prior = SimpleNamespace(verify=wide.prior.verify, run=_bind(wide.prior.run, transfer=SimpleNamespace(
    ORIGINAL=transfer.ORIGINAL, train_sample=train_sample)))
run = _bind(wide.run, ROOT=ROOT, prior=prior, folder=folder, prepare=prepare,
            record=record, software=software, recover=recover)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--train', action='store_true')
    mode.add_argument('--verify')
    cli.add_argument('--previous')
    run(**vars(cli.parse_args()))
