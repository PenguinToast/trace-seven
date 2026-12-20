"""Require a distinct, replayable E849 pair and bound the desktop handoff."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_queue
import curve_results
import descriptor_gate
import dual_queue
import frontier_plan as plan
import frontier_results as reader
import peer_follow
import stream_plan
import stream_space


class Frontier(unittest.TestCase):
    def test_reject_mixed_predecessor_and_successor(self):
        root = Path(self.enterContext(TemporaryDirectory()))/plan.TARGET.name
        root.mkdir()
        archive = root/'inputs.tar.gz'
        archive.write_bytes(b'local fixture')
        package = dict(version=1, image=cloud_queue.IMAGE, inputs=cloud_queue.digest(archive))
        jobs = plan.jobs()
        self.assertEqual(reader.protocol(), curve_results.study_for(plan.TARGET))
        self.assertEqual(peer_follow.predecessor('frontier'),
                         (stream_plan.TARGET, stream_plan.LAUNCH, 'stream.verified.json'))

        def deploy(pair, reverse=False):
            lanes = [[j['name']] for j in pair]
            (root/'lanes.json').write_text(json.dumps(lanes[::-1] if reverse else lanes))
            (root/'jobs.json').write_text(json.dumps(dict(package, jobs=pair)))
            return dual_queue.plan(root)

        self.assertEqual(tuple(p.name for p in deploy(jobs)[2][2:]), plan.WORKERS)
        for pair in (jobs[:1], jobs[::-1], stream_plan.jobs(), [jobs[0], stream_plan.jobs()[1]]):
            with self.assertRaises(ValueError):
                deploy(pair)
        with self.assertRaises(ValueError):
            deploy(jobs, True)

    def test_keep_training_reserve_and_both_closed_archives(self):
        self.assertEqual(stream_space.upload_limit(plan.TARGET.name), 3_000_000_000)
        self.assertEqual(stream_space.upload_limit(stream_plan.TARGET.name), 4_000_000_000)
        common = dict(launch=stream_plan.LAUNCH, committed=False)
        slots = {k: dict(files=649, bytes=348957707, missing=0) for k in ('0', '1')}
        inputs = dict(common, seed=False, total_bytes=697915414, slots=slots)
        tapes = dict(common, files=480, batches=[{}, {}], total_bytes=176000000)
        previews = dict(inputs=inputs, tapes=tapes)
        stream_space.inventory(previews, stream_plan)
        for edit in (dict(seed=True), dict(launch=plan.LAUNCH), dict(slots={'0': slots['0']})):
            with self.assertRaises(RuntimeError):
                stream_space.inventory(dict(previews, inputs=inputs | edit), stream_plan)
        with self.assertRaises(RuntimeError):
            stream_space.inventory(previews)

    def test_pair_timing_is_for_retention_only(self):
        blocks = {slot: [dict(start=i, carry=descriptor_gate.enabled(slot, i), games=3456,
                              interior_games=2592, seconds=16., interior_s=12.)
                         for i in range(8, 40, 4)] for slot in (0, 1)}
        self.assertEqual(reader.rates(blocks)['carry']['games'], 27648)
        blocks[1][0]['carry'] = blocks[0][0]['carry']
        with self.assertRaises(ValueError):
            reader.rates(blocks)


if __name__ == '__main__':
    unittest.main()
