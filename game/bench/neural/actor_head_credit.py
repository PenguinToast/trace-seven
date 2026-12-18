"""E278. Score pre-fitted controls on two independent Focus opening rotations.

Reconstruct CPU FP32 forecasts and the gradient of the last action
projection for accepted moves. Compare per-decision and whole-game
squared norms before PPO, entropy, clipping or optimizer state. The
archived actions came from BF16 sampling. This never executes a cloud
checkpoint. Only the locally transferred Scratch policy is evaluated.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_baseline import estimate, features
from native import SEATS, manual_schema
from paired_credit import advantage, histories, paired
from paired_forecast import PARENT, PINS, capture, digest, load
import rate_progress


# Commit to E195c rotation zero as the sole fit set before either new test.
FIT = 'fdc05a33b1c1933c89db3bf9a5161d8c96fdc718778280bbfeabe4ad50f6b55b'
SOURCE = '783c9547ac8eafcfa077464874a8cbbf86975a57f4d29304b3f552dabb74de29'
OPENINGS = {
    'focus-a': '2545179a68c9901c35be2918258829906c5ac70e7756139dceaccf4a35b77162',
    'focus-b': 'bd0638b2ff736f2c00733acf4221855b7222e37d81cb2356938253a9bd5dddc0',
}


def scores(inputs, prob, picks):
    """Rows of d log pi(move) / d final policy weight for the acting head."""
    chosen = inputs[torch.arange(len(inputs)), picks]
    return chosen - (inputs * prob[..., None]).sum(dim=1)


def squares(g, score, weights):
    if score.ndim != 2 or len(g.own) != len(score) or not np.isfinite(score).all():
        raise ValueError('Incomplete final-layer score evidence')
    base = advantage(g.own, g.result)
    adjustments = features(g) @ np.stack(list(weights.values())).T
    a = np.column_stack((base, base[:, None] - adjustments))
    step = (score*score).sum(axis=1) @ (a*a)
    total = np.square(a.T @ score).sum(axis=1)
    return np.stack((step, total))


def summary(rows):
    report = {}
    for k, mode in enumerate(('prompt', 'game')):
        y = np.stack(rows)[:, k]
        report[mode] = {label: paired(y[:, j], y[:, i] - y[:, j])
                        for label, i, j in [('own', 1, 0), ('gap', 2, 0), ('joint', 3, 0), ('joint_vs_own', 3, 1)]}
    return report


def measure(net, path, exe, fit):
    current, saved = [], {}

    def collect(slots, probs, picked, sizes):
        layer, = current
        current.clear()
        active = [i for i, n in enumerate(sizes) if n > 1]
        vec = scores(layer, probs, picked)[active].numpy().copy()
        for i, v in zip(active, vec, strict=True):
            saved.setdefault(slots[i], []).append(v)

    with net.policy[-1].register_forward_pre_hook(lambda m, x: current.append(x[0])):
        data = capture(net, path, exe, observer=collect)
    if current or len(data['games']) != 432:
        raise ValueError('Incomplete opening replay')
    results = [[], []]
    for i, game in enumerate(data['games']):
        for seat, g in enumerate(histories(game)):
            score = np.array(saved.pop(2*i+seat, []), dtype=np.float64).reshape(-1, net.width)
            results[seat].append(squares(g, score, fit[seat]))
    if saved:
        raise ValueError('Unmatched seat history')
    return dict(proof=data['proof'], **{k: summary(v) for k, v in zip(SEATS, results, strict=True)})


def fitted(path):
    # Pin numerical inputs without binding local timestamps, paths or replay speed.
    games = json.loads(path.read_bytes())['games']
    raw = json.dumps(games, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
    if hashlib.sha256(raw).hexdigest() != FIT:
        raise ValueError('Changed fit rotation')
    return [estimate(group) for group in zip(*(histories(g) for g in games), strict=True)]


def run(args):
    if digest(PARENT) != PINS[PARENT]:
        raise ValueError('Changed reference policy')
    fit = fitted(args.fit)
    schema = manual_schema(args.runtime, True, live_ice=True, subroutines=True, captions=True,
                           run_history=True, access_links=True, current_links=True)
    net, state = load(PARENT, schema, 'cpu')
    if state['metadata'].get('teacher_free') is not True or state['metadata'].get('transfer_from') != SOURCE:
        raise ValueError('Wrong teacher-free ancestor')
    exe_sha = digest(args.exe)
    out = {}
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        evidence = rate_progress.report(args.attempt, args.attempt/'campaign.log', transcripts=root)
        if set(evidence['trials']) != OPENINGS.keys():
            raise ValueError('Expected both Focus seeds')
        for name, expected in OPENINGS.items():
            trial = evidence['trials'][name]
            arm = next(iter(trial['arms']))
            path = root / name / arm / '0000.json'
            if trial['arms'][arm]['rounds'][0]['actions'] != expected:
                raise ValueError('Unexpected opening actions')
            result = measure(net, path, args.exe, fit)
            result['proof']['workload'] = path.relative_to(root).as_posix()
            out[name] = dict(receipt=trial['receipt'], actions=expected, **result)
            print(name, result['proof'], file=sys.stderr, flush=True)
    if digest(args.exe) != exe_sha:
        raise ValueError('Simulator changed during replay')
    return dict(fit=FIT, policy=PINS[PARENT], exe=exe_sha, torch=torch.__version__,
                coefficients=[{k: v.tolist() for k, v in w.items()} for w in fit], trials=out)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--fit', required=True, type=Path)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--runtime', required=True)
    torch.set_num_threads(3)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    print(json.dumps(run(parser.parse_args()), allow_nan=False, indent=2))
