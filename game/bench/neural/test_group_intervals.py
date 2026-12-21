"""E671. Exercise the two-grid readback with matched opening outcomes."""
from math import sqrt
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from curve import difference
from group_intervals import ordinary_progress, paired, report
from scorecard import Deal, FINAL, TRANSFER, Z


def row(delta, rival='hard', key='high'):
    rivals = {'transfer': TRANSFER, 'medium+guarded': ('medium', 'guarded')}.get(rival, (rival,))

    def panel(wins):
        return [Deal(divmod(i, 12), (), (), {('net', r): 'corp' if i < wins else 'runner' for r in rivals})
                for i in range(144)]

    new, old = max(0, delta), max(0, -delta)
    stats = difference(panel(new), panel(old), 'corp', rivals)
    ci = stats['paired95']
    m = len(rivals)
    return dict(update=40, seat='corp', opponent=rival, games=144*m, openings=144, gains=new*m, losses=old*m,
                control=old*m, control_caps=0, pp=100*stats['delta'], paired95_pp=[100*v for v in ci] if ci else None,
                **{key: new*m, key+'_caps': 0})


def study(key):
    devices = []
    for slot, change in enumerate((72, -36)):
        epoch = dict(choices=10+20*slot, entropy=.2+.4*slot, clip_fraction=.01, behavior_kl=.001)
        training = {arm: dict(epoch2={'16': epoch.copy(), '40': epoch.copy()}) for arm in ('control', key)}
        base = [row(change, rival, key) for rival in (*FINAL, 'medium+guarded', 'transfer')]
        rows = [dict(r, seat=seat, update=i) for i in (16, 40) for seat in ('corp', 'runner') for r in base]
        devices.append(dict(initial=slot, archive=slot, controls={r: f'{r}-{slot}' for r in FINAL},
                            detail=dict(training=training, rows=rows)))
    summary = [dict(update=x['update'], seat=x['seat'], opponent=x['opponent'], by_grid_pp=[x['pp'], y['pp']],
                    mean_pp=(x['pp']+y['pp'])/2) for x, y in zip(*(d['detail']['rows'] for d in devices), strict=True)]
    return dict(devices=devices, summary=summary)


class GroupIntervals(unittest.TestCase):
    def test_ordinary_progress_selects_mirrored_lanes_and_distinct_grids(self):
        studies = [study('balanced'), study('diagonal')]
        for k, data in enumerate(studies):
            for i, d in enumerate(data['devices']):
                seed = 2*k+i
                d.update(slot=i, seeds=[seed, seed], controls={r: f'{r}-{seed}' for r in FINAL}, rows=[])
                detail = d['detail']
                detail['parent'] = dict(checkpoint=i)
                for arm, stats in detail['training'].items():
                    stats[('balanced', 'diagonal')[k]] = arm != 'control'
                for r in detail['rows']:
                    if r['update'] == 40:
                        # Reverse the change for the second parent. Each grid
                        # has a 1/8 flip rate and the net pooled change is zero.
                        diff = (1 if i else -1)*r['games']//8
                        start = r['control']-diff
                        score = row(18 if i else -18, r['opponent'])
                        d['rows'].append(dict(lane=f'lane{i}', seed=seed, games=r['games'], direct=start,
                                              at16=r['control'], at40=r['control'], seat=r['seat'],
                                              opponent=r['opponent'], from_direct_40=score))
                        d['rows'].append(dict(d['rows'][-1], lane=f'lane{1-i}', at40=0))
        result = ordinary_progress(studies)
        hard = result['ordinary'][0]
        self.assertEqual(result['seeds'], [0, 1, 2, 3])
        self.assertEqual(hard['differences'], [-18, 18, -18, 18])
        self.assertEqual((hard['games'], hard['direct'], hard['at40']), (576, 72, 72))
        self.assertAlmostEqual(hard['paired95_pp'][1], Z*50*sqrt(.125*.875/143))
        with self.assertRaisesRegex(ValueError, 'Repeated seed'):
            ordinary_progress(studies + studies)
        studies[1]['devices'][1]['rows'][0]['at40'] = 0
        with self.assertRaisesRegex(ValueError, 'Ordinary lane'):
            ordinary_progress(studies)

    def test_forecast_preserves_probe_labels_and_checks_lane_order(self):
        data = study('shared')
        expected = report(data)
        for slot, (device, seed) in enumerate(zip(data['devices'], (1481, 1483), strict=True)):
            device.update(slot=slot, job=('forecast-a', 'forecast-b')[slot])
            arms = device['detail']['training']
            arms['probe'] = arms.pop('control')
            arms['probe'].update(seed=seed, lane=f'lane{slot}')
            arms['shared'].update(seed=seed, lane=f'lane{1-slot}')
            for row in device['detail']['rows']:
                row['probe'] = row.pop('control')
                row['probe_caps'] = row.pop('control_caps')
        result = report(data)
        self.assertEqual(result['epoch2']['probe'], expected['epoch2']['control'])
        for row, old in zip(result['paired'], expected['paired'], strict=True):
            self.assertEqual(row['probe'], old['control'])
            self.assertEqual(row['paired95_pp'], old['paired95_pp'])
        self.assertEqual(report(data), result)
        arms['shared']['lane'] = arms['probe']['lane']
        with self.assertRaisesRegex(ValueError, 'forecast contrast'):
            report(data)

    def test_balance_contrast_requires_both_crossed_assignments(self):
        data = study('balanced')
        for device in data['devices']:
            for arm, stats in device['detail']['training'].items():
                stats['balanced'] = arm == 'balanced'
        self.assertEqual(report(data)['treatment'], 'balanced')
        data['devices'][1]['detail']['training']['control']['balanced'] = True
        with self.assertRaisesRegex(ValueError, 'seat balance contrast'):
            report(data)

    def test_mechanics_diagnostics_follow_actual_choices_and_arm_assignment(self):
        data = study('without')
        for slot, device in enumerate(data['devices']):
            for name, arm in device['detail']['training'].items():
                arm['mechanics'] = .2 if name == 'control' else 0.
                for stats in arm['epoch2'].values():
                    stats.update(change_loss=slot + arm['mechanics'], value_mse=1 - slot)
        scores = report(data)['epoch2']
        self.assertAlmostEqual(scores['without']['40']['change_loss'], .75)
        self.assertAlmostEqual(scores['control']['16']['change_loss'], .95)
        self.assertAlmostEqual(scores['control']['40']['value_mse'], .25)
        data['devices'][1]['detail']['training']['without']['mechanics'] = .2
        with self.assertRaisesRegex(ValueError, 'mechanics contrast'):
            report(data)

    def test_repeated_rivals_do_not_add_independent_openings(self):
        for key in ('high', 'weighted', 'shifted', 'shared'):
            result = report(study(key))
            hard, *_, mixed, transfer = result['paired'][:6]
            self.assertEqual((transfer['games'], transfer['control'], transfer[key]), (864, 108, 216))
            self.assertEqual(transfer['differences'], [216, -108])
            for r in (hard, mixed, transfer):
                self.assertAlmostEqual(r['pp'], 12.5)
                half = Z*50*sqrt((.5*.5 + .25*.75)/143)
                self.assertAlmostEqual(r['paired95_pp'][0], 12.5-half)
                self.assertAlmostEqual(r['paired95_pp'][1], 12.5+half)
            self.assertAlmostEqual(result['epoch2'][key]['40']['entropy'], .5)

    def test_restore_clipped_width_and_omit_missing_uncertainty(self):
        edge = row(143)
        self.assertEqual(edge['paired95_pp'][1], 100.)
        result = paired([edge, row(-72)], 'high')
        self.assertAlmostEqual(result['paired95_pp'][1], 100*71/288 + Z*50*sqrt(1/144**2 + .25/143))
        self.assertIsNone(paired([row(0), edge], 'high')['paired95_pp'])
        edge['paired95_pp'][1] -= 1
        with self.assertRaises(ValueError):
            paired([edge, row(-72)], 'high')

    def test_reject_wrong_schedule_or_impossible_flips(self):
        for bad in (dict(openings=143), dict(games=432), dict(seat='runner'), dict(control_caps=-1),
                    dict(gains=73, losses=1), dict(gains=71)):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                paired([row(72), dict(row(72), **bad)], 'high')

    def test_reject_reused_grids_and_inconsistent_summaries_even_at_identical_mean(self):
        data = study('weighted')
        a, b = data['devices']
        b['controls']['past'] = a['controls']['past']
        with self.assertRaises(ValueError):
            report(data)
        b['controls']['past'] = 'fresh'
        data['summary'][0]['by_grid_pp'].reverse()
        with self.assertRaises(ValueError):
            report(data)
        data['summary'][0]['by_grid_pp'].reverse()
        medium = next(r for r in a['detail']['rows'] if r['opponent'] == 'medium')
        medium['control_caps'] = 1
        with self.assertRaises(ValueError):
            report(data)


if __name__ == '__main__':
    unittest.main()
