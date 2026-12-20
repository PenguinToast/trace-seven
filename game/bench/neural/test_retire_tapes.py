"""Synthetic terminal windows, fake R2 and a simulated worker. No worker code runs."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retire_tapes as tapes
import test_retire_rounds
import window_results


class TapeTests(unittest.TestCase):
    def setUp(self):
        self.fixture = f = test_retire_rounds.WindowRetirement()
        self.addCleanup(f.doCleanups)
        f.prepare()
        self.report = f.attempt/'window.verified.json'
        self.report.write_text(json.dumps(window_results.report(f.attempt)))
        (f.attempt/'selection.json').write_text(json.dumps(
            dict(attempt=f.attempt.name, project=f.spec.root, plan=f.spec.launch)))
        self.guard = Mock()
        self.removed = set()
        self.fail_readback = False

        def worker(ssh, command, launch, seed, pin):
            self.assertLess(len(command), 60000)
            payload, = f.command.call_args.args
            _, jobs, targets, archive, _, _, *protected = payload
            self.assertIsNone(archive)
            self.assertFalse(seed)
            if pin:
                self.assertTrue(protected)
            slots = {}
            for slot, target in targets.items():
                root = '.neural/'+jobs[int(slot)][0]
                for path in target:
                    self.assertRegex(path, '^'+root+r'/lane[01]/\d{4}(?:[.](?:choices|audit))?[.]json$')
                if protected:
                    self.assertEqual(set(protected[0][slot]), {p.rsplit('/',1)[0]+'/'+p.split('/')[-1][:4]
                                                              +'.ready.json' for p in target})
                present = set(target)-self.removed
                n = sum(len((str(2*int(p.split('/')[-1][:4])+int(p.split('/')[-2][-1]))
                             +p.split('/')[-1][4:]).encode()) for p in present)
                slots[slot] = dict(files=len(present), missing=len(target)-len(present), bytes=n)
                if pin and not self.fail_readback:
                    self.removed.update(target)
            token = tapes.digest(json.dumps(targets, sort_keys=True).encode())
            self.assertIn(pin, (None, token))
            return dict(launch=launch, seed=False, committed=pin is not None, token=token, slots=slots,
                        total_bytes=sum(v['bytes'] for v in slots.values()))
        f.dispatch.side_effect = worker

    def run_study(self, preview=None):
        f = self.fixture
        return tapes.retire(None, f.attempt, f.spec.launch, f.store, devices=['a', 'b'],
                            report=self.report, guard=self.guard, preview=preview)

    def test_exact_scope_and_all_batches_rechecked_before_commit(self):
        preview = self.run_study()
        self.assertEqual(preview['files'], 480)
        self.assertEqual(len(preview['batches']), 2)
        stale = deepcopy(preview)
        stale['batches'][-1]['token'] = '1'*64
        with self.assertRaisesRegex(ValueError, 'Stale'):
            self.run_study(stale)
        self.assertFalse(self.removed)
        self.assertEqual(self.run_study(preview), dict(preview, committed=True))
        self.assertEqual(len(self.removed), 480)

    def test_require_report_commitments_and_physical_readback(self):
        self.fail_readback = True
        with self.assertRaisesRegex(ValueError, 'readback'):
            self.run_study(self.run_study())
        proof = json.loads(self.report.read_bytes())
        proof['devices'][0]['window']['manifest'] = '0'*64
        self.report.write_text(json.dumps(proof))
        with self.assertRaisesRegex(ValueError, 'commitments'):
            self.run_study()
        self.assertFalse(self.removed)

    def test_archive_marker_mismatch_prevents_even_preview(self):
        original = tapes.heads.read_archive

        def changed(*args, **kwargs):
            files, hashes = original(*args, **kwargs)
            hashes['lane0/0013.choices.json'] = '0'*64
            return files, hashes

        with patch.object(tapes.heads, 'read_archive', side_effect=changed):
            with self.assertRaisesRegex(ValueError, 'committed evidence'):
                self.run_study()
        self.fixture.dispatch.assert_not_called()


if __name__ == '__main__':
    unittest.main()
