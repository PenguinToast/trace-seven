"""Check offline target coverage against the original menu and sparse edits."""
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import focus_suite as suite


def chunk(deal=0):
    def seat(targets):
        before = dict(options=targets, menus=int(bool(targets)), source=int(bool(targets)),
                      target=targets, coordinates=targets)
        stats = dict(options=4, patched=0, repaired=0, wrong_patch=0, regressed=0, edits=[],
                     before=before, after=before)
        return dict(steps=1, links=stats, targets=dict(stats, destinations={}))

    result = dict(games=1, passed=True, steps=2, corp=seat(0), runner=seat(4))
    # One of the two patched options still has an unrelated source error.
    target = result['runner']['targets']
    target.update(patched=2, repaired=1, after=dict(target['before'], options=3, target=2, coordinates=2),
                  edits=[[deal, 1, 4, i, [0]*5, [0, 0, 8+i, 1, i]] for i in range(2)],
                  destinations={'both/soleRun/14': 1, 'rust_only/subIndex/15': 1,
                                'ts_only/soleRun/14': 1, 'neither/subject/17': 1})
    return result


class FocusSuiteTest(unittest.TestCase):
    def test_current_requires_a_reference_for_every_detached_prompt_and_option(self):
        report = dict(menus=2, exact_menus=1, detached=2, detached_exact=1, missing_marker=1,
                      options=4, original_gaps=3, resolved=2, detached_resolved=1, unresolved=1,
                      unresolved_by_phase={'Identity/18': 1}, missing_by_prompt={'Identity/18/palisade': 1})
        side = dict(current=report, steps=2, links=dict(options=4, before=dict(options=3)),
                    by_zone={'18': dict(unknown=2)})
        self.assertEqual(suite.current_counts('corp', side)['corp_remaining_Identity/18'], 1)
        for change in (dict(detached=1), dict(detached_exact=3), dict(missing_marker=0),
                       dict(unresolved_by_phase={}), dict(missing_by_prompt={}), dict(exact_menus=2), dict(resolved=3),
                       dict(detached_resolved=3), dict(original_gaps=4), dict(menus=1), dict(options=True)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                suite.current_counts('corp', dict(side, current=dict(report, **change)))

    def test_exact_gate_catches_an_alias_even_with_no_unresolved_options(self):
        stats = dict(steps=2, options=5, current_menus=2, current_options=5, current_exact_menus=2,
                     current_missing_marker=0, current_unresolved=0)
        whole = {s + '_' + k: v for k, v in stats.items() for s in suite.SEATS}
        suite.require_exact(whole)
        for key, bad in (('runner_current_exact_menus', 1), ('corp_current_missing_marker', 1),
                         ('corp_current_options', 4), ('runner_current_unresolved', 1)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                suite.require_exact({**whole, key: bad})
        with self.assertRaises(ValueError):
            suite.require_exact({})

    def test_opt_in_requires_complete_per_seat_accounting(self):
        checked = [dict(steps=2)]
        result = chunk()
        for seat in suite.SEATS:
            result[seat]['targets'].pop('destinations')
        old = suite.summarize(result, checked, 0)
        self.assertFalse(any('_destinations_' in k for k in old))
        for seat in suite.SEATS:
            result = chunk()
            del result[seat]['targets']['destinations']
            with self.subTest(seat=seat), self.assertRaisesRegex(ValueError, 'Missing destination'):
                suite.summarize(result, checked, 0, destinations=True)
        for change in (dict(destinations={}), dict(destinations={'both/soleRun/14': 4}),
                       dict(after=dict(chunk()['runner']['targets']['after'], target=1))):
            result = chunk()
            result['runner']['targets'].update(change)
            with self.assertRaisesRegex(ValueError, 'Inconsistent destination'):
                suite.summarize(result, checked, 0, destinations=True)

    def test_reject_invalid_buckets_even_when_totals_match(self):
        for key, count in [('both/target/15', 1), ('both/soleRun/15', 1), ('either/soleRun/14', 1),
                           ('both/soleRun/14', True), ('both/soleRun/14', 1.0), ('neither/none/0', 0)]:
            result = chunk()
            counts = result['runner']['targets']['destinations']
            if count:
                del counts['both/soleRun/14']
            counts[key] = count
            with self.subTest(key=key, count=count), self.assertRaisesRegex(ValueError, 'Invalid destination'):
                suite.summarize(result, [dict(steps=2)], 0, destinations=True)
        with self.assertRaisesRegex(ValueError, 'Invalid destination'):
            suite.destination_counts('corp', chunk()['runner']['targets'])

    def test_stream_aggregates_two_chunks_and_pins_only_requested_sources(self):
        folder = Path(self.enterContext(TemporaryDirectory()))
        args = SimpleNamespace(iteration=2, trace=folder, exe=folder / 'verifier', runtime='bun',
                               workers=1, chunk=1)
        trace = folder / 'focus_trace.ts'
        self.enterContext(patch.object(suite, 'TRACE', trace))
        for path in (trace, args.exe):
            path.write_bytes(b'fixture')
        for suffix, data in [('', dict(seed='fixed', forced_passes=True, games=2)), ('.choices', [[1], [2]]),
                             ('.audit', dict(checked=[dict(deal=i, steps=2, passes=1) for i in range(2)]))]:
            (folder / f'0002{suffix}.json').write_text(json.dumps(data))
        oracle = self.enterContext(patch.object(suite.subprocess, 'Popen'))
        oracle.return_value.__enter__.return_value.wait.return_value = 0
        verify = self.enterContext(patch.object(suite.subprocess, 'run'))
        verify.side_effect = [SimpleNamespace(stdout=json.dumps(chunk(i)), returncode=0) for i in (0, 1, 0, 1)]
        baseline = suite.run(args)
        self.assertNotIn('link_probe', baseline)
        self.assertNotIn('tensor', baseline)
        for name in ('link_probe', 'tensor'):
            (folder / f'{name}.ts').write_bytes(name.encode())
        args.destinations = True
        report = suite.run(args)
        self.assertEqual([call.args[0].count('--destinations') for call in oracle.call_args_list], [0, 0, 1, 1])
        for name in ('link_probe', 'tensor'):
            self.assertEqual(report.pop(name), hashlib.sha256(name.encode()).hexdigest())
        for key in chunk()['runner']['targets']['destinations']:
            self.assertEqual(report.pop('runner_destinations_' + key), 2)
        self.assertEqual(report, baseline)


if __name__ == '__main__':
    unittest.main()
