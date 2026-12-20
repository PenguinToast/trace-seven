"""E900 eligibility checks. Only synthetic archives, reports and lease evidence."""
from contextlib import chdir
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import relay_plan as source
import relay_results
import retire_inputs
import retire_tapes as tapes
import stream_space as space
import stride_plan as target
import test_circuit_retirement as archive_fixture


class ClosedRelay(unittest.TestCase):
    def setUp(self):
        # Exercise the same 480-marker training-only archive as Circuit.
        # The reader still has to recognize Relay's distinct scope and parents.
        self.enterContext(patch.object(archive_fixture, 'plan', source))
        archive_fixture.CircuitRetirement.setUp(self)

    def test_committed_repairs_are_removable_but_markers_and_weights_are_not(self):
        archive_fixture.CircuitRetirement.test_full_window_includes_only_committed_repairs(self)

    def test_only_source_inputs_of_the_original_pair_are_eligible(self):
        jobs, lanes = source.jobs(), [[k] for k in source.SEEDS]
        pins = {path: self.parents[job][lane]['checkpoint'] for job, lane, path in source.paths()}
        files = pins | {'.neural/relay-a/lane0/0239.pt': '0'*64, '.neural/study/stride-a/parent.pt': '1'*64}
        read = retire_inputs._training_inputs
        self.assertEqual(read(self.root, self.launch, jobs, lanes, files), pins)
        self.assertEqual(tapes._protocol(self.root.name, self.launch).seeds, source.SEEDS)
        with self.assertRaises(ValueError):
            tapes._protocol(self.root.name, source.source.LAUNCH)
        altered = files | {'.neural/study/relay-b/lane1.pt': pins['.neural/study/relay-a/lane1.pt']}
        for key, pair, inputs in ((source.source.LAUNCH, jobs, files), (self.launch, jobs[::-1], files),
                                  (self.launch, jobs, altered)):
            with self.assertRaises(ValueError):
                read(self.root, key, pair, lanes, inputs)


class StrideHandoff(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.key = 'c'*64
        self.enterContext(patch.multiple(target, PLAN='d'*64, LAUNCH=self.key))
        self.folder = target.TARGET.absolute()/('attempt-'+'a'*32)
        self.after = source.TARGET.absolute()/space.RELAY_ATTEMPT
        for folder in (self.folder, self.after):
            folder.mkdir(parents=True)
        selection = self.after/'selection.json'
        selection.write_text('{}')
        self.enterContext(patch.object(space, 'RELAY_SELECTION', space.d.digest(selection)))
        self.receipt = self.after/'lease.json'
        self.receipt.write_text('{}')
        self.enterContext(patch.object(space.shared_failed, 'LEASE', space.d.digest(self.receipt)))
        result = dict(games=414720, devices=['a', 'b'])
        self.report = self.after/'relay.verified.json'
        self.report.write_text(json.dumps(result))
        self.enterContext(patch.object(relay_results, 'report', return_value=result))
        self.origins = self.folder.parent/'origins.json'
        self.origins.write_text(json.dumps(dict(report=target.parents.digest(target.parents.canonical(result)))))
        self.signed = dict(origins=space.d.digest(self.origins))
        self.enterContext(patch.object(target, '_sealed', return_value=(self.signed, None, None)))

    def scope(self):
        return space.scope(self.folder, self.key, self.after, self.receipt, space.shared_failed.INSTANCE)

    def test_only_the_exact_attempt_report_and_signed_successor_qualify(self):
        self.assertEqual(self.scope(), (source, self.report.name))
        with patch.object(target, 'PLAN', None), self.assertRaisesRegex(RuntimeError, 'sealed stride'):
            self.scope()
        self.origins.write_text(json.dumps(dict(report='b'*64)))
        self.signed['origins'] = space.d.digest(self.origins)
        with self.assertRaisesRegex(RuntimeError, 'Stride predecessor proof'):
            self.scope()
        self.report.write_text('{"games":207360}')
        with self.assertRaisesRegex(RuntimeError, 'Changed streaming predecessor'):
            self.scope()
        (self.after/'selection.json').write_text('{"after":false}')
        with self.assertRaisesRegex(RuntimeError, 'Wrong stream handoff'):
            self.scope()
        (self.after/'retire-window.intent.json').touch()
        with self.assertRaisesRegex(RuntimeError, 'online E859 retirement'):
            self.scope()

    def test_both_shared_seed_and_missing_tapes_block_retirement(self):
        self.assertEqual(space.upload_limit(space.STRIDE)+space.LIVE_BYTES, 9_000_000_000)
        base = dict(launch=source.LAUNCH, seed=False, committed=False)

        def slots(files, size):
            return dict(base, slots={s: dict(files=files, bytes=size, missing=0) for s in ('0', '1')},
                        total_bytes=size*2)

        rows = dict(inputs=slots(664, 480_070_098), tapes=dict(launch=source.LAUNCH, committed=False,
                    files=2880, total_bytes=20_000, batches=[slots(144, 1000) for _ in range(10)]))
        space.inventory(rows, source)
        for field, bad in (('seed', True), ('total_bytes', 960_140_197), ('launch', source.source.LAUNCH)):
            with patch.dict(rows['inputs'], {field: bad}), self.assertRaises(RuntimeError):
                space.inventory(rows, source)
        for key in ('inputs', 'tapes'):
            changed = deepcopy(rows)
            entry = changed[key] if key == 'inputs' else changed[key]['batches'][0]
            entry['slots']['1']['missing'] = 1
            with self.assertRaises(RuntimeError):
                space.inventory(changed, source)


if __name__ == '__main__':
    unittest.main()
