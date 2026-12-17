"""Small synthetic panels, real schedule and checkpoint/log verification."""
from functools import cache
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lr_study import BLOCK, END, LANE, SCALES, START, study
from panel import digest
from scale import assignments, schedule, stats
from scorecard import FINAL
from test_scorecard import fixtures


def write(path, value):
    path.write_text(json.dumps(value), encoding='utf8')


@cache
def assignment(prefix, start):
    fixed = dict(training=prefix, games=BLOCK)
    return assignments(fixed, dict(start=start, end=start + BLOCK, curriculum=.1, past=start - BLOCK))[0]


def block(root, fixed, step, prior, past=None):
    start, end = step['start'], step['end']
    path = root / f'imitation-{end:06d}.pt'
    origin = fixed.get('anchor', {}).get('games', 0)
    meta = dict(teacher_free=False, games=start, belief_mode='shared',
                progress_schedule=dict(start=origin, initial=0., fade=origin + 8192))
    draw = assignment(fixed['training'], start)
    rollout = hashlib.sha256(draw.encode()).hexdigest()
    logs = [dict(prior_choices=prior), meta,
            dict(rollout_sha256=rollout, scheduled=BLOCK, completed=BLOCK, practice=0,
                 actor_gae=.8, value_lambda=.95, ordinary_finishes={'corp/points': BLOCK},
                 learner={'runner': 10}, ordinary_by_pilot={}, advantage_rms={}, schedule=draw)]
    for i, kl in enumerate((.004, .002)):
        epoch = dict(choices=5, behavior_kl=kl)
        if fixed['imitation_lr_scale'] != 12:
            epoch['clip_fraction'] = (.04, .03)[i]
        logs.append(dict(ppo=epoch))
    logs.append(dict(seconds=900., peak_MiB=12))
    lines = list(map(json.dumps, logs))
    log = path.with_suffix('.123.log')
    log.write_text('\n'.join(lines), encoding='utf8')
    torch.save(dict(schema={'version': 2}, catalog_hash='5'*64, config=fixed['config'],
                    model={'weight': torch.tensor([step['lr']])}, metadata=dict(meta, games=end),
                    optimizer=dict(param_groups=[dict(lr=step['lr'])]), step=prior + 10), path)
    record = dict(**step, **stats(lines, .8), log=log.name, sha256=digest(path))
    if past:
        record['past_sha256'] = past
    write(path.with_suffix('.json'), record)
    return record['sha256']


def panel(root, fixed, end, checkpoint):
    name = f'imitation-{end:06d}'
    folder = root / f'{name}-panel-test'
    folder.mkdir()
    write(root / f'{name}-dev.json', dict(lane=LANE, end=end, report=folder.name))
    scale = fixed['imitation_lr_scale']
    for opponent in FINAL:
        rows = list(fixtures(4, (opponent,), cached=True))
        for row in rows:
            row.update(seed=17, deals=fixed['training'] + '-development', checkpoint=checkpoint,
                       binary=True, workers=2, parallel=4, groups=1, deterministic=True,
                       selective=True, headless=True, temperature=.6)
            if 'net' not in (row['corp'], row['runner']):
                continue
            seat = 'corp' if row['corp'] == 'net' else 'runner'
            wins = {2: 2, 6: 3, 12: 3}[scale]
            if scale == 12 and fixed['training'] == 'B' and seat == 'runner':
                wins = 2
            if opponent == 'hard':
                wins = 4 if scale == 12 else 0
            won = row['index'] < (1 if end == START else wins)
            row['outcome']['winner'] = 'corp' if (seat == 'corp') == won else 'runner'
        (folder / f'{opponent}.jsonl').write_text('\n'.join(map(json.dumps, rows)), encoding='utf8')


class RateStudyTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.parent = Path(tmp.name)/'origin'
        self.parent.mkdir()
        origin = dict(source='e'*64, config=dict(width=32), imitation='1'*64, rival='3'*64,
                      games=BLOCK, training='parent', progress=0., fade=8192, imitation_lr_scale=2.)
        steps = list(schedule(START, BLOCK, 2, lane=LANE))[-2:]
        write(self.parent/'experiment.json', dict(fixed=origin, steps=steps))
        past, model = [block(self.parent, origin, s, i*10) for i, s in enumerate(steps)]
        anchor = dict(games=START, parent=digest(self.parent/'experiment.json'), source=origin['source'],
                      models=dict(imitation=model), past=dict(imitation=past))
        self.roots = []
        for prefix in ('A', 'B'):
            for scale in SCALES:
                root = Path(tmp.name)/f'{prefix}-{scale}'
                root.mkdir()
                self.roots.append(root)
                fixed = dict(origin, anchor=anchor, lane=LANE, training=prefix, imitation_lr_scale=scale,
                             source='f'*64, deterministic=True, evaluation=4, groups=1, workers=2, parallel=4,
                             temperature=.6, binary=True, headless=True)
                steps = list(schedule(END, BLOCK, scale, lane=LANE))[-2:]
                write(root/'experiment.json', dict(fixed=fixed, steps=steps))
                block(root, fixed, steps[0], 20, past)
                final = block(root, fixed, steps[1], 30, model)
                panel(root, fixed, START, model)
                panel(root, fixed, END, final)

    def test_both_seats_in_both_repeats_and_no_hard_selection(self):
        report = study(self.roots, self.parent)
        self.assertEqual(report['exploratory_transfer_both_seats_both_repeats'], [
            dict(scale=2, vs_initial=True, vs_control=None),
            dict(scale=6, vs_initial=True, vs_control=True),
            dict(scale=12, vs_initial=True, vs_control=False)])
        a, b = report['repeats']
        self.assertNotEqual(a['first_rollout'], b['first_rollout'])
        arm = a['arms'][1]
        self.assertEqual(arm['seconds'], 1800)
        self.assertEqual(len(arm['rows']), 10)
        row = next(r for r in arm['rows'] if r['seat'] == 'runner' and r['group'] == 'transfer')
        self.assertEqual((row['initial'], row['wins'], row['wins_per_hour']), (3, 9, 12))
        self.assertEqual((row['vs_control']['pp'], row['vs_initial']['pp']), (25, 50))
        self.assertAlmostEqual(row['vs_control']['paired95_pp'][0], 25 - 1.959964*25, places=4)
        self.assertEqual([(x['max_kl'], x['final_kl'], x['max_clip'], x['final_clip'])
                          for x in arm['blocks']], [(.004, .002, .04, .03)]*2)
        self.assertIsNone(b['arms'][2]['blocks'][0]['final_clip'])

    def test_reject_reused_prefix_changed_source_and_swapped_rates(self):
        with self.assertRaisesRegex(ValueError, 'prefixes'):
            study(self.roots[:3]*2, self.parent)
        with self.assertRaisesRegex(ValueError, '2x'):
            study(list(reversed(self.roots)), self.parent)
        file = self.roots[-1]/'experiment.json'
        plan = json.loads(file.read_bytes())
        plan['fixed']['source'] = 'a'*64
        write(file, plan)
        with self.assertRaisesRegex(ValueError, 'settings'):
            study(self.roots, self.parent)

    def test_reject_reserved_past_and_first_rollout_mismatch(self):
        root = self.roots[1]
        file = root/f'imitation-{START + BLOCK}.json'
        info = json.loads(file.read_bytes())
        write(file, dict(info, past_sha256='3'*64))
        with self.assertRaisesRegex(ValueError, 'opponent'):
            study(self.roots, self.parent)
        write(file, info)
        log = root/info['log']
        rows = list(map(json.loads, log.read_text().splitlines()))
        rows[2]['rollout_sha256'] = '8'*64
        log.write_text('\n'.join(map(json.dumps, rows)))
        with self.assertRaisesRegex(ValueError, 'First rollout'):
            study(self.roots, self.parent)


if __name__ == '__main__':
    unittest.main()
