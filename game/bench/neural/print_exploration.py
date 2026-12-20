"""E700. Counterfactual public print offsets on frozen E686 Runner paths.

From game/ run python -IB bench/neural/print_exploration.py with Bun on PATH.
Chronology, legal menus and recurrent inputs always follow the archived play.
No outcomes, private labels, fitted probes or strategy features are used.
"""
import base64
from collections import defaultdict
from hashlib import sha256
from itertools import groupby
import json
import os
from pathlib import Path
import subprocess
import sys

if __name__ == '__main__':
    os.environ['CUDA_VISIBLE_DEVICES'] = '-1'
    for key in ('OMP_NUM_THREADS', 'MKL_NUM_THREADS', 'OPENBLAS_NUM_THREADS'):
        os.environ[key] = '1'
import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from recall_probe import ROOT, SLOTS, batch_rows, frozen, require


def cohorts():
    """Descriptive groups from two older training studies, never used for sampling."""
    def read(path, digest):
        raw = (Path('.neural') / path).read_bytes()
        require(sha256(raw).hexdigest() == digest, 'Different coverage source')
        return json.loads(raw)

    cards = read('coverage-e652/cards.json', '3c33cbd9d8f2a449aebe5d5b343002540a3ad641794e45cd9996d2c1db5fafa1')
    reports = [read('coverage-e652/report.json', '7b86aa23c02d8990189647bb63bae3f5166198301de360cde30f8d56a605bb55'),
               read('temperature-e656/dense.json', '2f0edfe8ec1969bcaf911ebe626c3698e6f8f584b8f8e07a009657d2ba4a03f2')]
    ids = sorted(row[0] for row in cards)
    runner = {k for k, _, kind, side, _ in cards if side == 'runner' and kind != 'identity'}
    def both(k, field):
        return [r['all']['designs'].get(k, {}).get(field, 0) for r in reports]

    frequent = {k for k in runner if min(both(k, 'offered')) >= 100}
    low = {k for k in frequent if max(both(k, 'selected')) < 10}
    require((len(frequent), len(low)) == (104, 27), 'Different Runner groups')
    return ids, {name: {ids.index(k) + 1 for k in keys} for name, keys in
                 [('all', runner), ('low', low), ('frequent_other', frequent - low)]}


@torch.inference_mode()
def score(net, frames, main):
    hidden = torch.zeros(1, net.width)
    menus = []
    for start in range(0, len(frames), 96):
        rows = frames[start:start+96]
        batch = batch_rows(rows, net.device, net.spec)
        require((batch[0][:, 0] == 1).all().item(), 'Mixed seat history')
        logits, _, _, hidden = net(*batch, hidden=hidden, compute_belief=False)
        for i, row in enumerate(rows):
            n = int(row[1])
            if n > 1:
                actions = batch[2][i, :n, :2].numpy()
                probs = logits[i, :n].double().softmax(0).numpy()
                require(np.isfinite(probs).all(), 'Invalid frozen scores')
                menus.append((actions[:, 0], actions[:, 1], probs, main[start+i]))
    return menus


def collect(ids):
    lines = subprocess.check_output(['bun', 'bench/neural/offline/recall_coverage.ts',
                                     ROOT.parent, '--frames']).splitlines()
    summary = json.loads(lines.pop())['all']
    groups = groupby(map(json.loads, lines), lambda r: (r['arm'], r['deal']))
    games, digest = [], sha256()
    for arm in 'ab':
        net = frozen(arm)
        require(list(net.spec['cardIds']) == ids, 'Different print catalogue')
        for deal in SLOTS:
            key, stream = next(groups)
            require(key == (arm, deal), 'Wrong registration order')
            rows = list(stream)
            frames = []
            for row in rows:
                raw = base64.b64decode(row['frame'], validate=True)
                digest.update(raw)
                frames.append(np.frombuffer(raw, '<i2'))
            games.append(score(net, frames, [r['menu'] for r in rows]))
    require(next(groups, None) is None and len(games) == summary['games'] == 46 and
            len(lines) == summary['runnerRows'] == 15810 and
            sum(map(len, games)) == summary['voluntary'] == 14311 and
            sum(row[3] for g in games for row in g) == summary['menus'] == 2563 and
            digest.hexdigest() == '7954e199cf975f8c46fc40ae4cc0778c738f10b75fcf69642abfd3a5a311321e',
            'Different archive or menus')
    return games


def exposure(q):
    """Integrate categorical draws conditional on offsets, then average over draws."""
    zero, once = np.ones(q.shape[1]), np.zeros(q.shape[1])
    for p in q:
        once = once*(1-p) + zero*p
        zero *= 1-p
    return np.array([q.sum(0).mean(), (1-zero).mean(), (1-zero-once).mean()])


def measure(menus, signs, magnitude):
    """One sign per visible print, including copies and non-play actions.

    Marginal laws (including clean-to-offset KL) match at every menu. For the
    independent condition, rotate distinct independent sign vectors into each
    main menu, preserving the same finite sample on that menu. Apply this to
    the antithetic half separately, so no path sees a vector and its negation.
    """
    s = len(signs)
    require(not signs[:, 0].any(), 'Anonymous action offset')
    signs = np.concatenate((signs, -signs))
    kl, main_kl, main_index = 0., 0., 0
    offered = defaultdict(list)
    for ids, kinds, p, main in menus:
        offset = magnitude * signs[:, ids]
        mass = p * np.exp(offset)
        norm = mass.sum(1)
        loss = (np.log(norm) - offset @ p).mean()
        kl += loss
        if main:
            main_kl += loss
            require(main_index < s, 'Not enough independent draws')
            for k in np.unique(ids[kinds == 4]):
                require(k > 0, 'Anonymous play')
                q = mass[:, (ids == k) & (kinds == 4)].sum(1) / norm
                offered[k].append((main_index, q))
            main_index += 1
    result = {}
    for k, visits in offered.items():
        q = np.stack([v for _, v in visits])
        iid = np.stack([np.roll(v.reshape(2, s), m, axis=1).ravel() for m, v in visits])
        result[k] = len(visits), exposure(q), exposure(iid)
    return kl, main_kl, result


def experiment(games, groups, magnitude, draws=512):
    rng = np.random.default_rng(700)
    terms = defaultdict(list)
    kl, main_kl = 0., 0.
    for menus in games:
        signs = rng.choice([-1., 1.], size=(draws, 1 + max(max(r[0]) for r in menus)))
        signs[:, 0] = 0.
        loss, main, result = measure(menus, signs, magnitude)
        kl += loss
        main_kl += main
        require(result.keys() <= groups['all'], 'Wrong side or play kind')
        for k, item in result.items():
            terms[k].append(item)
    out = dict(kl_per_voluntary=kl/sum(map(len, games)),
               kl_per_main=main_kl/sum(r[3] for g in games for r in g))
    for name, group in groups.items():
        keys = terms.keys() & group
        rows = [row for k in keys for row in terms[k]]
        stats = dict(titles=len(keys), title_games=len(rows), offers=sum(r[0] for r in rows))
        for i, variant in enumerate(('consistent', 'independent'), 1):
            values = np.sum([r[i] for r in rows], axis=0)
            stats[variant] = dict(zip(('selections', 'ever', 'repeated'), values.tolist()))
        require(abs(stats['consistent']['selections'] - stats['independent']['selections']) < 1e-8,
                'Unmatched marginal exposure')
        out[name] = stats
    return out


if __name__ == '__main__':
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    catalogue, groups = cohorts()
    games = collect(catalogue)
    print(json.dumps({m: experiment(games, groups, m) for m in (0., .25, .5, 1.)}, indent=2))
