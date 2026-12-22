"""E1265. Compare two consecutive four-course spans on the same four Scratch learners.

From the trusted operator game/ with CUDA hidden, use -IB scaling_halves.py
--report SHA256 --end SHA256 --outcomes SHA256. Pin reach.verified.json,
through-240.json and the ordered 48-file outcome digest (scored_history)
independently before use. Verify Reach before retiring its physical archives.
Older courses use published development evidence only. No games are played.

All gains are percentage points. Differences subtract the first four courses
from the last four. The matched sums exclude the seven fresh-shuffle jumps.
Cell and crossed-family intervals condition on these four training histories.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular
import course_trend as trend
from course_trend import FIELDS, FINAL, LANES, MID, ROUNDS, SIDES, interval, panels, require, resample
import scaling_extension as previous
import scored_history as history
from span_window import _bind


COURSES = (*previous.COURSES, 'reach')
HALF = 4 * previous.GAMES
ATTEMPTS = {
    'relay': ('e859', 'e9aff00db0bd4ba1bd1aa98cc5b76553'),
    'stride': ('e900', '7f243bde3ab3411fa2802d47d4d18a1a'),
    'credit': ('e991', '959e0d37d25b49c6b0a8efaa39d04e4d'),
    'cache': ('e1027', 'fa68ec0aeee54ab2837aef97c11e2dd2'),
    'sweep': ('e1100', 'c804e8dbce1f407291d42e6d15e97081'),
    'sustain': ('e1148', '09035fdda6d7497986ba8fd92eb33604'),
    'grow': ('e1201', '7b33529f9d214026b95823d0d297fb63'),
    'reach': ('e1239', '075bff81df194a22a844dd8d3f011253'),
}
PREFIX = {0: '00dfd0747c45947251411851b217812f3df75641d7d3e9b6b2fc0a505ee415be',
          MID: '1aeb89a0296cd245ae2115724523719c51708bca6707f73a2684562afd938234'}
E1235 = '91acc0fb90fbf98c315b5ab9a90004849b59dab339dc4c4475aff8b92aa6a4ca'
REACH = 'reach.verified.json'


def _read(path, expected):
    raw = regular(path).read_bytes()
    require(sha256(raw).hexdigest() == expected, 'Wrong publication '+str(path))
    return json.loads(raw)


def _attempt(field):
    name = field.receipt.split('.')[0]
    number, token = ATTEMPTS[name]
    root = Path('.neural')
    require(field.receipt == name+'.verified.json'
            and field.plan.TARGET == root/f'cloud-{name}-{number}'
            and field.root == root/f'{name}-field-{number}', 'Unexpected study scope')
    return field.plan.TARGET/('attempt-'+token)


def _prefix(proof, earlier):
    require(all(proof[k] == earlier[k] for k in ('reference', 'linux_reference', 'controls'))
            and all(proof['panels'][j][key] == value for j, group in earlier['panels'].items()
                    for key, value in group.items())
            and all(proof['growth'][k] == v for k, v in earlier['growth'].items()),
            'Changed Reach prefix or controls')


def _terminal(field, attempt, trained, proof):
    require(field.receipt == REACH and attempt == _attempt(field), 'Wrong Reach attempt')
    require(set(proof['panels']) == set(proof['controls']) == set(field.rule.SEEDS)
            and all(set(values) == {f'{lane}-{t}' for lane in LANES for t in (0, MID, ROUNDS)}
                    for values in proof['panels'].values())
            and all(set(values) == set(FINAL) for values in proof['controls'].values()),
            'Wrong Reach development scope')
    for age, pin in PREFIX.items():
        _prefix(proof, _read(field.root/f'through-{age}.json', pin))
    # Force the full verifier, binding the original signed launch, controller
    # receipts, Grow ancestry, both archives, accepted workloads and clocks.
    checked = field.results.report(attempt, controller=regular(attempt/'campaign.log'))
    require(json.dumps(trained, sort_keys=True, allow_nan=False)
            == json.dumps(checked, sort_keys=True, allow_nan=False),
            'Reach report disagrees with terminal verification')


def _budget(field, trained, proof):
    require(trained['games'] == 4*previous.GAMES and len(field.rule.SEEDS) == 2, 'Incomplete course')
    for device, job in zip(trained['devices'], field.rule.SEEDS, strict=True):
        require(device['job'] == job and device['games'] == 2*previous.GAMES
                and set(device['training']) == set(LANES), 'Wrong training pair')
        for slot, lane in enumerate(LANES):
            run = device['training'][lane]
            require(run['seed'] == field.rule.SEEDS[job][slot] and run['rate'] == field.rule.rate(job, slot)
                    and run['games'] == previous.GAMES and run['epochs'] == 2 and run['updates'] == ROUNDS,
                    'Unmatched training budget or stream')
    clock = trained['pooled']
    hours = clock['gpu_seconds']/14400 if clock else None
    require(proof['mean_gpu_hours_per_learner'] == hours, 'Wrong course GPU hours')


def _reader(report, end, outcomes):
    require(all(isinstance(s, str) and re.fullmatch('[0-9a-f]{64}', s) for s in (report, end, outcomes))
            and len({report, end, outcomes}) == 3, 'Expected three independent Reach SHA-256 pins')
    pins = history.PINS | {REACH: (report, None, end)}

    def reports(field, requested):
        stamp, _, expected = pins[field.receipt]
        require(requested == expected, 'Wrong terminal scores')
        attempt = _attempt(field)
        path = attempt/field.receipt
        trained = _read(path, stamp)
        proof = _read(field.root/f'through-{ROUNDS}.json', expected)
        _budget(field, trained, proof)
        if field.receipt == REACH:
            _terminal(field, attempt, trained, proof)
        return path, trained, proof

    # Local bindings leave the live score readers and their allowlists intact.
    return _bind(history.scores_only, PINS=pins, OUTCOMES=history.OUTCOMES | {REACH: outcomes},
                 _reports=reports)


def _assemble(names, reader, end):
    series = [(panels.study(**{name: True}), end if name == 'reach' else history.PINS[name+'.verified.json'][2])
              for name in names]
    return _bind(trend.assemble, historical_scores=reader)(series, scores_only=True)


def _prior(hours, data, draws):
    """Reproduce the seven-course E1235 analysis from the first 21 panels."""
    summary = dict(hours=hours[:7], courses=previous.COURSES, opponents=FINAL,
                   results={s: previous.compare(data[s][:7], draws) for s in SIDES})
    raw = json.dumps(summary, sort_keys=True, allow_nan=False).encode()
    require(sha256(raw).hexdigest() == E1235, 'E1235 no longer reproduces')


def _changes(panel, draws):
    """Each row below is learner by physical pair. Reuse each draw for every contrast."""
    early, late, total = previous.fit(panel[:4]), previous.fit(panel[4:]), previous.fit(panel)
    gains = panel[:, :, -1] - panel[:, :, 0]
    redraws = panel[1:, :, 0] - panel[:-1, :, -1]
    direct = panel[-1, :, -1] - panel[0, :, 0]
    require(np.allclose(gains.sum(0) + redraws.sum(0), direct), 'Broken endpoint decomposition')
    first, second = gains[:4].sum(0), gains[4:].sum(0)
    values = dict(
        first_four=early, next_four=late, all_eight=total,
        fit_difference=late-early, rate_change_per_100k=(late-early)*(100_000/HALF),
        first_four_matched=first, next_four_matched=second, matched_difference=second-first,
        all_matched=first+second, all_redraws=redraws.sum(0), endpoint=direct,
        mean_gain=gains.mean(0), mean_redraw=redraws.mean(0),
        mean_gain_minus_mean_redraw=gains.mean(0)-redraws.mean(0),
        final=panel[-1, :, -1])
    values.update({f'gain_{i}': change for i, change in enumerate(gains)})
    values.update({f'redraw_{i}': change for i, change in enumerate(redraws)})
    cells = np.stack([v.mean(0) for v in values.values()], axis=1)
    sampled = {key: weights@cells for key, weights in zip(('cell', 'family'), draws, strict=True)}
    result = {name: {key: interval(cells[:, i].mean(), x[:, i]) for key, x in sampled.items()}
              for i, name in enumerate(values)}
    result['by_learner'] = {k: values[k].mean(1).tolist()
                            for k in ('first_four', 'next_four', 'all_eight', 'all_matched')}
    result['gains'] = [result.pop(f'gain_{i}') for i in range(len(gains))]
    result['redraws'] = [result.pop(f'redraw_{i}') for i in range(len(redraws))]
    return result


def compare(table, draws):
    """One seat. Keep both evaluations at every same-weight boundary, at equal training age."""
    require(table.ndim == 6 and table.shape[:3] == (8, 4, 3) and table.shape[3] > 0
            and table.shape[4:] == (2, 4) and np.isin(table, [0, 1]).all(), 'Incomplete eight-course grid')
    controls = table[..., 1, :]
    require((controls == controls[:, :, :1]).all() and (controls[:, ::2] == controls[:, 1::2]).all(),
            'Changed shared reference')
    result = {}
    for field, rivals in FIELDS.items():
        # Pool the two related learners on each opening before any resampling.
        # Count the shared control once per device when reporting totals.
        net = table[..., 0, list(rivals)]
        hard = controls[..., list(rivals)]
        panel = 100*net.mean(-1)
        reference = 100*hard.mean(-1)
        result[field] = dict(
            raw=_changes(panel, draws), vs_control=_changes(panel-reference, draws),
            wins=net.sum((1, 3, 4)).tolist(), games=4*table.shape[3]*len(rivals),
            control_wins=hard[:, ::2, 0].sum((1, 2, 3)).tolist(), control_games=2*table.shape[3]*len(rivals))
    return result


def report(archive, end, outcomes):
    require(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'CPU analysis only')
    reader = _reader(archive, end, outcomes)
    keys, hours, data = _assemble(COURSES, reader, end)
    draws = resample(keys, draws=8000)
    _prior(hours, data, draws)
    return dict(courses=COURSES, opponents=FINAL, games_per_half_per_learner=HALF,
                hours=hours, historical=E1235, reach=dict(report=archive, end=end, outcomes=outcomes),
                results={s: compare(data[s], draws) for s in SIDES})


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--report', dest='archive', required=True, help='SHA-256 of the verified Reach training report')
    cli.add_argument('--end', required=True, help='SHA-256 of the Reach through-240 publication')
    cli.add_argument('--outcomes', required=True, help='Ordered SHA-256 of the 48 Reach score files')
    print(json.dumps(report(**vars(cli.parse_args())), sort_keys=True, allow_nan=False))
