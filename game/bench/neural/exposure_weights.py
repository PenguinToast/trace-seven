"""E1062. Balance Corp identity exposure for an offline Runner actor study.

Predeclared treatment. For every ordinary game let n be the Corp identity
count in that format over the full signed training schedule, ignoring both
lesson slots. Set w = clip(c / sqrt(n), 0.5, 2). Solve for c separately in
each round and format so its total equals the number of ordinary games
in that block. Shuffle only the resulting values for a placebo. Neither
the strength of an identity nor any outcomes or policy scores enter w.

Run exposure_weights.py [E983_ATTEMPT] from the CPU operator game directory
with CUDA hidden. Supplying the attempt also counts voluntary Runner choices
on the two archived base-arm tapes at zero-based update 16. The decision
mass is descriptive. No weights are applied to a model or written to disk.
"""
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import require


BLOCKS = (('standard', 0, 161), ('open', 161, 430))
FORMATS = ('standard',)*161 + ('open',)*269 + ('starter', 'boosted')
LO, HI = .5, 2.
SHUFFLE = 1062
SAMPLE = 16


def _ids(doc):
    """Validate the entire indexed schedule, including slots outside the requested row."""
    require(isinstance(doc, dict) and isinstance(doc.get('decks'), list) and doc['decks']
            and isinstance(doc.get('registrations'), list) and doc['registrations'], 'Empty schedule')
    decks = doc['decks']
    known = {}
    for deck in decks:
        require(isinstance(deck, dict) and deck.get('side') in ('corp', 'runner')
                and isinstance(deck.get('identity'), str) and deck['identity'].strip()
                and deck.get('format') in ('standard', 'open', 'starter', 'boosted'), 'Invalid deck metadata')
        require(known.setdefault(deck['identity'], deck['side']) == deck['side'], 'Identity changed side')
    result = []
    for row in doc['registrations']:
        require(isinstance(row, list) and len(row) == 432, 'Expected 432 game slots')
        identities = []
        for fmt, pair in zip(FORMATS, row, strict=True):
            require(isinstance(pair, list) and len(pair) == 2
                    and all(type(j) is int and 0 <= j < len(decks) for j in pair), 'Invalid deck index')
            corp, runner = decks[pair[0]], decks[pair[1]]
            require(corp['side'] == 'corp' and runner['side'] == 'runner'
                    and corp['format'] == runner['format'] == fmt, 'Changed seat, format or lesson')
            identities.append(corp['identity'])
        result.append(identities)
    return result


def _scale(counts):
    root = np.sqrt(counts)
    lo, hi = LO*root.min(), HI*root.max()
    for _ in range(60):
        mid = (lo+hi)*.5
        if np.clip(mid/root, LO, HI).sum() < len(root):
            lo = mid
        else:
            hi = mid
    result = np.clip(hi/root, LO, HI)
    require(abs(result.sum()-len(root)) < 1e-10, 'Unbalanced format weights')
    return result


def _counts(rows):
    return [Counter(k for row in rows for k in row[a:b]) for _, a, b in BLOCKS]


def _row(rows, frequencies, iteration, shuffle):
    require(type(iteration) is int and 0 <= iteration < len(rows), 'Expected a zero-based training round')
    require(shuffle is None or type(shuffle) is int and 0 <= shuffle < 2**64, 'Invalid shuffle seed')
    values = np.ones(432, dtype=np.float64)
    for index, (_, a, b) in enumerate(BLOCKS):
        values[a:b] = _scale([frequencies[index][k] for k in rows[iteration][a:b]])
        if shuffle is not None:
            generator = np.random.Generator(np.random.PCG64([shuffle, iteration, index]))
            generator.shuffle(values[a:b])
    return values


def weights(doc, iteration, *, shuffle=None):
    """Return fresh float64[432] in original deal order. Both lessons always have weight one."""
    rows = _ids(doc)
    return _row(rows, _counts(rows), iteration, shuffle)


def _catalogue(doc):
    """Check the signed schedule against the game's public printed identities."""
    raw = Path(__file__).resolve().parents[2]/'data/cards.json'
    cards = {c['id']: c for c in json.loads(raw.read_text(encoding='utf8'))}
    for deck in doc['decks']:
        card = cards.get(deck['identity'])
        require(card is not None and card['type'] == 'identity' and card['side'] == deck['side'],
                'Unknown or wrong-side identity')
    return {name: i for i, name in enumerate(sorted(cards), 1)}


class _Seat:
    """Read only the first visible Corp identity, menu widths and row counts."""
    def __init__(self, corp):
        self.expected = corp
        self.rows = self.voluntary = 0

    def append(self, row):
        if not self.rows:
            board = row[52:52+int(row[0])*32].reshape(-1, 32)
            require(board[board[:, 1] == 3, 0].tolist() == [self.expected],
                    'Registered Corp identity differs from observation')
        self.rows += 1
        self.voluntary += int(row[1] > 1)


def _counts_from_tape(task, ids, decisions):
    """Keep the existing verifier. Discard each tensor as soon as it is counted."""
    import anchor_drift
    import curve_replay
    from span_window import _bind

    seats = [[_Seat(k), _Seat(k)] for k in ids]
    def counted(stream, *args):
        wrapper = anchor_drift.Capture(stream)
        wrapper.seats = seats
        result = curve_replay.check_frames(wrapper, *args)
        require(wrapper.frame is None, 'Incomplete training frame')
        return result

    checked = _bind(curve_replay.replay, check_frames=counted)(task)
    require(checked['games'] == len(seats) == 432 and checked['rows'] == sum(s.rows for p in seats for s in p)
            and all(s.rows > 0 for p in seats for s in p)
            and sum(s.voluntary for p in seats for s in p) == decisions, 'Unmatched PPO choices')
    return np.array([runner.voluntary for _, runner in seats], dtype=np.int64)


def _decisions(attempt, doc, card_ids):
    """Use the fixed E983 base-arm update 16. No evaluation game enters the sample."""
    import anchor_drift as source
    from checkpoint_window import regular
    from context_registration import records

    require(attempt.parent == source.plan.TARGET.absolute() and attempt.resolve(strict=True) == attempt,
            'Wrong E983 attempt')
    raw = regular(attempt/'tempo.verified.json').read_bytes()
    require(sha256(raw).hexdigest() == 'c6627363fbd773fc885d715b76012e82b18b4875467e6ffd7887d7faa57897e6'
            and sha256(regular(source.EXE).read_bytes()).hexdigest() == source.PIN, 'Wrong E983 evidence')
    pairs = [list(pair) for pair in records(doc, source.plan.ROUNDS)[SAMPLE]]
    expected = [card_ids[c['identity']] for c, _ in pairs]
    result = {}
    for job, meta in zip(source.plan.jobs(), json.loads(raw)['devices'], strict=True):
        name = job['name']
        files, window, digest = source.published_window.read(attempt, job)
        require(digest == meta['archive'] and window['terminal'] and window['count'] == 80,
                'Unexpected tempo publication')
        lane = meta['detail']['training']['base']['lane']
        stem = f'{lane}/{SAMPLE:04d}'
        marker = files[stem+'.ready.json']
        require(sha256(marker).hexdigest() == window['markers'][stem], 'Invalid training marker')
        task = source.curve_replay._task(source.EXE, name, stem, files)
        work = json.loads(task[2])
        require(work['pairs'] == pairs and work['seed'] == f'{name}-0/{SAMPLE}/0', 'Wrong game assignment')
        result[name] = _counts_from_tape(task, expected, json.loads(marker)['log'][-4]['decisions'])
        del files
    require(set(result) == {'tempo-a', 'tempo-b'}, 'Missing base arm')
    return result


def _shares(labels, mass, arms, order):
    """Fixed top/bottom groups from scheduled game counts, never selected by observed lengths."""
    require(mass.shape == labels.shape and mass.sum() > 0 and np.all(mass >= 0), 'Invalid sample size')
    top, bottom = (np.isin(labels, group) for group in (order[:4], order[-4:]))
    require(not np.any(top & bottom), 'Overlapping identity groups')
    result = {}
    for arm, values in arms.items():
        require(values.shape == labels.shape and np.all((values >= LO) & (values <= HI)), 'Invalid weights')
        w = mass*values
        total = w.sum()
        result[arm] = dict(top4=float(w[top].sum()/total), bottom4=float(w[bottom].sum()/total),
                           mean_weight=float(total/mass.sum()),
                           effective_fraction=float(total**2/((w*values).sum()*mass.sum())))
    return dict(observations=int(mass.sum()), shares=result)


def report(doc, attempt=None):
    rows = _ids(doc)
    cards = _catalogue(doc)
    frequencies = _counts(rows)
    counts = frequencies[0]+frequencies[1]
    # Resolve ties by the public catalogue key before seeing any decisions.
    order = sorted(counts, key=lambda k: (-counts[k], k))
    ids = np.array([row[:430] for row in rows])
    arms = {'ordinary': np.ones(ids.shape)}
    for name, seed in [('balanced', None), ('shuffled', SHUFFLE)]:
        arms[name] = np.stack([_row(rows, frequencies, i, seed)[:430] for i in range(len(rows))])
    totals = _shares(ids, np.ones(ids.shape), arms, order)
    totals.update(identities=len(order), top=order[:4], bottom=order[-4:],
                  min_count=counts[order[-1]], max_count=counts[order[0]])
    result = dict(games=totals, iteration=SAMPLE, shuffle=SHUFFLE,
                  hashes={k: sha256(weights(doc, SAMPLE, shuffle=s).astype('<f8').tobytes()).hexdigest()
                          for k, s in [('balanced', None), ('shuffled', SHUFFLE)]})
    if attempt is not None:
        decisions = _decisions(attempt, doc, cards)
        result['lessons'] = {k: int(v[430:].sum()) for k, v in decisions.items()}
        result['runner'] = {}
        targeted = {k: v[SAMPLE] for k, v in arms.items()}
        for name, sample in [*decisions.items(), ('both', sum(decisions.values()))]:
            result['runner'][name] = _shares(ids[SAMPLE], sample[:430], targeted, order)
    return result


if __name__ == '__main__':
    import argparse
    from context_registration import training
    import tempo_registration

    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path, nargs='?')
    args = cli.parse_args()
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Expected CPU-only operator')
    schedule = training('cloud-tempo-e983', tempo_registration.TABLE)
    print(json.dumps(report(schedule, args.attempt.absolute() if args.attempt else None), allow_nan=False))
