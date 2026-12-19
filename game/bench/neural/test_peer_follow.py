"""E541 admission and peer input boundaries. No leases, models or sockets."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import input_delta
import lean_plan
import lean_results
import peer_follow
import peer_plan
import retire_rounds


class PeerAdmission(unittest.TestCase):
    def test_warm_parent_is_named_per_pair_and_past_is_reserved(self):
        for group in ('ab', 'cd'):
            spec = peer_plan.study(group)
            self.assertEqual(retire_rounds.window_reader(spec.TARGET.name).protocol().launch, spec.LAUNCH)
            a, b = peer_plan.jobs(spec)
            self.assertEqual(cloud_queue.harness_for(a), 'queue_peer.py')
            for i, value in ((5, b['args'][5]), (7, a['args'][5])):
                altered = a['args'].copy()
                altered[i] = value
                with self.assertRaises(ValueError):
                    cloud_queue.harness_for(dict(a, args=altered))

    def test_delta_only_permits_the_four_peer_files(self):
        for i in range(4):
            name = f'.neural/peers-e538/peer-{i}.pt'
            self.assertEqual(input_delta._member(name, 8, 'bun').name, name)
        for suffix in ('peer-4.pt', 'peer-00.pt', 'peer-0.json', 'past.pt', '../peer-1.pt', 'other/peer-0.pt'):
            with self.assertRaises(ValueError):
                input_delta._member('.neural/peers-e538/'+suffix, 8, 'bun')

    def test_unrelated_probe_can_fail_numerically_but_must_finish(self):
        with TemporaryDirectory() as tmp, patch.object(lean_results, 'report') as reader:
            earlier = Path(tmp).resolve()
            reader.return_value = dict(pins={'launch': lean_plan.LAUNCH}, devices=[{}, {}], exact=False)
            self.assertFalse(peer_follow.signed_off('ab', earlier, 'lean.verified.json'))
            reader.assert_not_called()
            self.assertTrue(peer_follow.signed_off('ab', earlier, 'lean.verified.json', recover_probe=True))
            reader.return_value['devices'].pop()
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off('ab', earlier, 'lean.verified.json', recover_probe=True)
            self.assertFalse(peer_follow.signed_off('cd', earlier, 'peer.verified.json', recover_probe=True))

    def test_no_second_pair_before_both_first_jobs_are_verified(self):
        with TemporaryDirectory() as tmp:
            earlier = Path(tmp).resolve()
            _, key, filename = peer_follow.predecessor('cd')
            self.assertEqual(key, peer_plan.study('ab').LAUNCH)
            proof = dict(devices=[{'job': 'peer-a'}, {'job': 'peer-b'}], balanced=False,
                         games_per_arm={'40': 34560})
            (earlier/filename).write_text(json.dumps(proof))
            self.assertTrue(peer_follow.signed_off('cd', earlier, filename))
            proof['devices'].pop()
            (earlier/filename).write_text(json.dumps(proof))
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off('cd', earlier, filename)

    def test_long_run_has_distinct_predecessor_and_budget_check(self):
        expected, launch, proof = peer_follow.predecessor('span')
        cd = peer_plan.study('cd')
        self.assertEqual((expected, launch), (cd.TARGET, cd.LAUNCH))
        with TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            (folder/proof).write_text(json.dumps(dict(
                devices=[{'job': name} for name in cd.SEEDS], balanced=False, games_per_arm={'40': 34560})))
            self.assertTrue(peer_follow.signed_off('span', folder, proof))
            with self.assertRaises(RuntimeError):
                peer_follow.signed_off('cd', folder, proof)
        vast = peer_follow.follow.d.v
        receipt = Path('.neural/project/attempt/lease.json')
        lease = dict(hourly_limit=1.)
        with (patch.object(peer_follow.time, 'time', return_value=1000),
              patch.object(vast, 'project_deadline', return_value=9000),
              patch.object(vast, 'day_reservation') as budget,
              patch.object(peer_follow, 'room', return_value=8_499_999_999) as room):
            self.assertFalse(peer_follow.admit('span', receipt, lease))
            budget.assert_not_called()
            room.return_value += 1
            self.assertTrue(peer_follow.admit('span', receipt, lease))
            budget.assert_called_once_with(Path('.neural'), 1000, 300, 1., gpus=2)
            budget.side_effect = RuntimeError('exhausted')
            with self.assertRaisesRegex(RuntimeError, 'exhausted'):
                peer_follow.admit('span', receipt, lease)


if __name__ == '__main__':
    unittest.main()
