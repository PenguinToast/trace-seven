"""Restrict Ascent retirement to the verified, closed Stitch pair."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_space as a
import checkpoint_window
from dual_report import digest
import window_archive as window


class AscentSpace(unittest.TestCase):
    def test_only_four_authenticated_staging_bases(self):
        bases = [(p.TARGET.absolute(), p.LAUNCH) for p in a.BASES]
        a.check_bases(bases)
        for bad in (bases[1:], bases[::-1], [(bases[0][0], bases[1][1]), *bases[1:]],
                    [*bases, (a.prior.response_deploy.TARGET.absolute(), a.prior.response_deploy.LAUNCH)]):
            with self.assertRaisesRegex(RuntimeError, 'staging bases'):
                a.check_bases(bad)

    def test_active_window_protocol_and_all_retained_checkpoints(self):
        spec = a.retire_rounds.window_reader(a.source.TARGET.name).protocol()
        jobs = a.source.jobs()
        self.assertEqual((spec.launch, spec.rounds, a.source.MID), (a.source.LAUNCH, 40, 16))
        self.assertEqual(tuple(spec.seeds), tuple(j['name'] for j in jobs))
        self.assertEqual(len(jobs), 2)
        # The sparse archive omits 20. The retirement helper must still
        # protect 20 physically, in addition to every measured checkpoint.
        measured = {k: digest(k.encode()) for k in checkpoint_window.retention(80)}
        for job in jobs:
            self.assertFalse(a.cloud_queue.span_job(job))
            self.assertEqual(job['args'][2:4], ['--window-curve', '40'])
            root = job['outputs'][0]+'/'
            markers = {f'lane{i}/{n:04d}': digest(f'{i}/{n}'.encode())
                       for i in (0, 1) for n in range(40)}
            omitted = {k+'.pt': digest(k.encode()) for k in markers if k+'.pt' not in measured}
            manifest = dict(initial=measured['scratch.pt'], markers=markers, omitted=omitted)
            proof = dict(manifest=digest(window.encode(manifest)), measured=measured,
                         omitted_commitments=omitted)
            with patch.object(window, 'validate', return_value=manifest):
                targets, protected = a.retire_rounds._window_targets(
                    Path('fixture'), job, dict(job=job['name'], window=proof))
            self.assertEqual(set(targets), {root+f'lane{i}/{n-1:04d}.pt' for i in (0, 1)
                                            for n in range(1, 41) if n not in (16, 20, 40)})
            self.assertEqual(set(protected), {root+k+'.ready.json' for k in markers}
                             | {root+'scratch.pt'} | {root+f'lane{i}/{n-1:04d}.pt' for i in (0, 1)
                                                      for n in (16, 20, 40)})

    def test_never_repeat_after_partial_dispatch_or_staging(self):
        keys = ('intent', 'done', 'complete')
        stage = ('staging', 'deployed')
        evidence = {'launch': 'a'*64}
        live = set()
        with patch.object(a.os.path, 'lexists', side_effect=live.__contains__), \
                patch.object(a.owner, '_read', return_value=evidence):
            def resume():
                return a._already_retired(*keys, stage, lambda: dict(launch='a'*64))

            self.assertFalse(resume())
            for partial in (keys[:1], keys[:2], keys[1:], stage[:1], stage[1:]):
                live.clear()
                live.update(partial)
                with self.assertRaisesRegex(RuntimeError, 'Inspect incomplete'):
                    resume()
            live.update(keys)
            self.assertTrue(resume())
            evidence['launch'] = 'b'*64
            with self.assertRaisesRegex(RuntimeError, 'Inspect incomplete'):
                resume()

    def test_require_exact_unchanged_commit_and_both_workers(self):
        slots = {k: dict(files=74, bytes=2_315_839_472, missing=0) for k in ('0', '1')}
        intent = dict(launch=a.source.LAUNCH, committed=False, token='a'*64, seed=False,
                      slots=slots, total_bytes=4_631_678_944)
        done = dict(intent, committed=True)
        self.assertEqual(a.validate(intent, done), intent['total_bytes'])
        for bad in (dict(done, token='b'*64), intent, dict(done, seed=True)):
            with self.assertRaises(RuntimeError):
                a.validate(intent, bad)
        bad = deepcopy(intent)
        bad['slots']['0']['files'] -= 1
        for row in (bad, dict(intent, launch='b'*64), dict(intent, seed=True), dict(intent, committed=True),
                    dict(intent, slots={'0': slots['0']}), dict(intent, total_bytes=intent['total_bytes']+1)):
            with self.assertRaises(RuntimeError):
                a.validate(row, dict(row, committed=True))


if __name__ == '__main__':
    unittest.main()
