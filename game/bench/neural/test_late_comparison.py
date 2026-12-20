"""Synthetic handoff checks. No archive, engine or training process required."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import late_comparison as cmp


class LateComparison(unittest.TestCase):
    def test_lane_key_selects_original_workload_and_scored_control(self):
        with patch.object(cmp.late, 'member', return_value=b'unchanged') as get:
            for key, seed in zip(cmp.CONTROLS, (619, 631, 641, 643), strict=True):
                job, lane = key.rsplit('-', 1)
                pin = cmp.CONTROLS[key]
                self.assertEqual(pin['seed'], seed)
                archive = cmp.ATTEMPT/(job+'.tar.gz')
                prefix = f'.neural/{job}/lane{lane}'
                self.assertEqual(cmp.workload_bytes(key), b'unchanged')
                get.assert_called_with(archive, cmp.ARCHIVES[job], prefix+'-workload.json', cmp.curve.WORKLOADS[key])
                cmp.control_bytes(key)
                get.assert_called_with(archive, cmp.ARCHIVES[job], prefix+'/0039.pt', pin['checkpoint'])
            with self.assertRaises(KeyError):
                cmp.control_bytes('window-a-2')

    def test_schedule_and_physically_verified_endpoint_must_match_one_lane(self):
        key = 'window-a-0'
        pin = cmp.CONTROLS[key]
        measured = {'lane0/0039.pt': pin['checkpoint']}
        device = dict(job='window-a', archive=pin['archive'], initial=cmp.late.warm_rate.TRANSFER,
                      seeds=[619, 631], endpoints=dict(lane0=pin['checkpoint']), window=dict(measured=measured),
                      training=dict(lane0=dict(updates=40, epochs=2, games=17280)),
                      coverage=dict(lane0=dict(backward=15390)))
        cmp.check_lane(device, key)
        with patch.dict(device, seeds=[631, 619]), self.assertRaises(ValueError):
            cmp.check_lane(device, key)
        measured['lane0/0039.pt'] = cmp.CONTROLS['window-a-1']['checkpoint']
        with self.assertRaises(ValueError):
            cmp.check_lane(device, key)

    def test_late_branch_starts_fresh_and_control_age_is_checked_for_all_slots(self):
        key = 'window-b-1'
        origin = cmp.late.PARENTS['horizon-f']
        shared = dict(schema=dict(profile=cmp.late.PROFILE), catalog_hash='hash', config={})
        parent = dict(shared, step=origin['step'], metadata=dict(teacher_free=True, profile=cmp.late.PROFILE,
                                                               transfer_from=origin['source']))
        meta = dict(teacher_free=True, games=17280, profile=cmp.late.PROFILE, source='.neural/window-b/scratch.pt',
                    ppo_no_prefill=True, catalogue_padding=True)
        slots = {i: dict(step=torch.tensor(15076)) for i in range(100)}
        control = dict(shared, step=80, metadata=meta, optimizer=dict(state=slots))
        cmp.check_pair(key, parent, control)
        for invalid in [dict(optimizer={}), dict(step=cmp.late.PARENTS['horizon-e']['step']),
                        dict(schema=dict(profile='manual-compact-10-pass'))]:
            with self.assertRaises(ValueError):
                cmp.check_pair(key, dict(parent, **invalid), control)
        slots[99]['step'] -= 1
        with self.assertRaisesRegex(ValueError, 'optimizer'):
            cmp.check_pair(key, parent, control)


if __name__ == '__main__':
    unittest.main()
