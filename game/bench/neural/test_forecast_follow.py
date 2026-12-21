"""E907 retained-lease routing, using synthetic inputs and local receipts only."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud
import cloud_queue
import curve_results
import dual_queue
import forecast_plan as plan
import peer_follow
import stream_follow
import stride_plan as prior
import stride_results
import window_archive


class ForecastFollow(unittest.TestCase):
    def test_require_both_pins_and_the_exact_paired_jobs(self):
        root = Path(self.enterContext(TemporaryDirectory()))/plan.TARGET.name
        root.mkdir()
        archive = root/'inputs.tar.gz'
        archive.write_bytes(b'synthetic package')
        jobs = plan.jobs()
        (root/'jobs.json').write_text(json.dumps(dict(version=1, image=cloud_queue.IMAGE,
                                                     inputs=cloud_queue.digest(archive), jobs=jobs)))
        (root/'lanes.json').write_text(json.dumps([[j['name']] for j in jobs]))
        (root/'files.json').write_text('{}')
        _, launch, payload = dual_queue.plan(root)
        self.assertEqual(tuple(p.name for p in payload[2:]), plan.WORKERS)
        pin = plan.fingerprint(plan.read_plan(root))
        first = SimpleNamespace(key=launch, name=jobs[0]['name'], spec=jobs[0])
        for manifest, key in ((None, launch), (pin, None), ('invalid', launch)):
            with patch.object(plan, 'PLAN', manifest), patch.object(plan, 'LAUNCH', key):
                with self.assertRaises(ValueError):
                    stream_follow.pinned(root, launch)
                with self.assertRaises(ValueError):
                    async_cloud.freeze_bound(first)
        with patch.object(plan, 'PLAN', pin), patch.object(plan, 'LAUNCH', launch):
            self.assertEqual(curve_results.study_for(root).manifest, pin)
            self.assertEqual(stream_follow.pinned(root, launch)[0], jobs)
            for job in jobs:
                self.assertIs(cloud_queue.window_validator(job), window_archive)
                item = SimpleNamespace(key=launch, name=job['name'], spec=job)
                self.assertEqual(async_cloud.freeze_bound(item), 512 << 20)
            for key, spec in ((prior.LAUNCH, jobs[0]), (launch, jobs[1])):
                with self.assertRaises(ValueError):
                    async_cloud.freeze_bound(SimpleNamespace(name=first.name, key=key, spec=spec))
            (root/'files.json').write_text('{"different": true}')
            with self.assertRaisesRegex(RuntimeError, 'forecast assignment'):
                stream_follow.pinned(root, launch)

    def test_stride_receipt_recomputed_and_reservation_enforced(self):
        root, key, filename = peer_follow.predecessor('forecast')
        self.assertEqual((root, key, filename), (prior.TARGET, prior.LAUNCH, 'stride.verified.json'))
        base = Path(self.enterContext(TemporaryDirectory())).resolve()
        attempt = base/'attempt'
        attempt.mkdir()
        result = dict(games=414720, archives={'stride-a': 'a'*64, 'stride-b': 'b'*64})
        with (patch.object(prior, 'TARGET', base),
              patch.object(stride_results, 'protocol', return_value=SimpleNamespace(launch=key)),
              patch.object(stride_results, 'report', return_value=result) as read):
            self.assertFalse(peer_follow.signed_off('forecast', attempt, filename))
            (attempt/filename).write_text(json.dumps(result))
            self.assertTrue(peer_follow.signed_off('forecast', attempt, filename))
            read.assert_called_once_with(attempt)
            (attempt/filename).write_text(json.dumps(dict(result, games=1)))
            with self.assertRaisesRegex(RuntimeError, 'predecessor proof'):
                peer_follow.signed_off('forecast', attempt, filename)
        receipt = base/'project'/'lease'/'lease.json'
        vast = stream_follow.d.v
        with (patch.object(peer_follow.time, 'time', return_value=3000),
              patch.object(vast, 'project_deadline', return_value=30000),
              patch.object(vast, 'day_reservation') as reserve,
              patch.object(peer_follow, 'room', side_effect=[9_999_999_999, 10_000_000_000])):
            self.assertFalse(peer_follow.admit('forecast', receipt, dict(hourly_limit=1.1)))
            self.assertTrue(peer_follow.admit('forecast', receipt, dict(hourly_limit=1.1)))
            reserve.assert_called_once_with(base, 3000, 300, 1.1, gpus=2)


if __name__ == '__main__':
    unittest.main()
