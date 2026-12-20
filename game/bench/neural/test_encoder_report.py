"""Operator checks for paired graph fidelity, coverage and end-to-end PPO clocks."""
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import encoder_graph_plan as plan
import encoder_report as report
from input_delta import _member
from segment_plan import windows_json
from test_union_report import example, tape


class ArchivedEncoder(unittest.TestCase):
    def test_check_uses_sealed_scripts_and_rejects_replacements(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()
        scripts = {name: sha256(name.encode()).hexdigest() for name in plan.SCRIPTS}
        lib = plan.worker.LIB.as_posix()
        data = {'bun': b'bun', lib: b'library', **{plan.PREFIX+k: k.encode() for k in scripts}}
        manifest = {k: sha256(v).hexdigest() for k, v in data.items()}
        archive = root/'inputs.tar.gz'
        with tarfile.open(archive, 'w:gz', format=tarfile.GNU_FORMAT) as out:
            previous = None
            for name in ['bun', *sorted(set(data)-{'bun'})]:
                out.addfile(_member(name, len(data[name]), previous), BytesIO(data[name]))
                previous = name
        jobs, lanes = plan.jobs()
        config = dict(jobs=jobs, inputs=sha256(archive.read_bytes()).hexdigest())
        (root/'jobs.json').write_bytes(windows_json(config))
        (root/'lanes.json').write_bytes(windows_json(lanes))
        (root/'files.json').write_bytes(json.dumps(manifest, sort_keys=True).encode())
        # Isolate E606 and the operator payload. Verify the real E631 archive
        # with no working checkout or local copy of its compiled library.
        pin = plan.fingerprint([config, lanes, manifest])
        self.enterContext(patch.multiple(plan, HERE=Path.cwd()/'missing'/'sources',
                                         TARGET=root, SCRIPTS=scripts, PLAN=pin))
        self.enterContext(patch.object(plan.worker, 'LIB_SHA', manifest[lib]))
        self.enterContext(patch.object(plan, '_parent', side_effect=lambda: ({}, {'bun': manifest['bun'], lib: 'old'})))
        self.enterContext(patch.object(plan, 'members'))
        launch = self.enterContext(patch.object(plan.dual_queue, 'plan', return_value=(None, plan.LAUNCH)))
        self.assertEqual(plan.build(check=True)['plan'], pin)
        with patch.dict(scripts, {'encoder_pack.py': '0'*64}), self.assertRaisesRegex(ValueError, 'inputs'):
            plan.build(check=True)
        launch.return_value = (None, 'wrong')
        with self.assertRaisesRegex(ValueError, 'pins'):
            plan.build(check=True)
        launch.return_value = (None, plan.LAUNCH)
        archive.write_bytes(archive.read_bytes()+b'changed')
        with self.assertRaisesRegex(ValueError, 'compressed package'):
            plan.build(check=True)


class EncoderReport(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(report.union.fixture, 'tape', tape))
        self.records, self.header, self.ticks = example()
        for slot, (process,) in self.records.items():
            trial = process['trial']
            trial['library'] = report.queue_encoder_graph.LIB_SHA
            for i, row in enumerate(trial['results']):
                if not row['size']:
                    continue
                del row['coverage']
                row['size'] //= 8
                row['stores_sha256'] = 'e'*64
                graph = row['size'] == 2
                row['graph'] = dict(eligible=302-slot, dynamic=7+slot, captures=3 if graph else 0,
                                    capture_host_s=(4. if i < 3 else i/8) if graph else 0.,
                                    readout=6_100_000)

    def test_captures_are_inside_the_two_pass_clock_and_counts_are_per_tape(self):
        before = deepcopy(self.records)
        result = report.analyze(self.records, self.header, self.ticks)
        self.assertEqual(self.records, before)
        json.dumps(result, allow_nan=False)
        totals = result['combined']
        self.assertEqual((totals['games'], totals['decisions']), (864, 299001))
        dense, eager, graph = (totals['arms'][str(i)] for i in range(3))
        self.assertEqual((dense['warm_s'], eager['warm_s'], graph['warm_s']), (112., 80., 88.))
        self.assertEqual((graph['ratio'], graph['eager_ratio']), (112/88, 80/88))
        self.assertEqual((graph['layout_s'], graph['ppo_s']), (8., [40., 40.]))
        self.assertEqual(graph['per_repeat_capture_host_s'], [3/8, 8/8, 5/8, 6/8])
        self.assertEqual(graph['capture_host_s'], 22/8)
        self.assertEqual(graph['graph'], dict(eligible=603, dynamic=15, captures=6, readout=12_200_000))
        self.assertEqual(eager['graph']['captures'], 0)
        for i, device in enumerate(result['devices']):
            self.assertEqual(device['cold_capture_host_s'], 4.)
            arm = device['combined']['arms']['2']
            self.assertEqual(arm['activity_pct'], 56+i)
            self.assertEqual(arm['ratio'], (26+i*4)/(24-i*4))

    def test_even_consistent_repeats_must_match_the_other_packed_arm(self):
        for change in (lambda r: r.update(stores_sha256='c'*64),
                       lambda r: r.update(projected=r['projected']+1),
                       lambda r: r.update(max_parameter_error=1e-4),
                       lambda r: r['ppo'][1].update(entropy=.3),
                       lambda r: r['graph'].update(eligible=300, dynamic=9),
                       lambda r: r['graph'].update(readout=6_200_000)):
            records = deepcopy(self.records)
            for row in records[0][0]['trial']['results']:
                if row['size'] == 2:
                    change(row)
            with self.assertRaisesRegex(ValueError, 'eager'):
                report.analyze(records, self.header, self.ticks)

    def test_reject_invalid_graph_schedule_coverage_and_capture_clocks(self):
        for bad in (dict(eligible=True), dict(dynamic=-1), dict(dynamic=4),
                    dict(readout=5_999_999), dict(readout=6_100_000.), dict(captures=False),
                    dict(unknown=0)):
            records = deepcopy(self.records)
            for row in records[0][0]['trial']['results']:
                if row['size']:
                    row['graph'].update(bad)
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                report.analyze(records, self.header, self.ticks)
        for i, bad in ((1, dict(captures=1)), (4, dict(capture_host_s=.1)),
                       (2, dict(captures=0)), (3, dict(captures=4)), (8, dict(captures=2)),
                       (2, dict(capture_host_s=0.)), (3, dict(capture_host_s=float('nan'))),
                       (8, dict(capture_host_s=23.))):
            records = deepcopy(self.records)
            records[0][0]['trial']['results'][i]['graph'].update(bad)
            with self.subTest(index=i, bad=bad), self.assertRaises(ValueError):
                report.analyze(records, self.header, self.ticks)

    def test_reject_changed_references_and_misattributed_work(self):
        for change in (lambda t: t.update(library=report.union.queue_union.LIB_SHA),
                       lambda t: t['input'].update(behavior_sha256='wrong'),
                       lambda t: t['results'][0].update(stores_sha256='0'*64),
                       lambda t: t['results'][5].pop('coverage'),
                       lambda t: t['results'][1].update(coverage={}),
                       lambda t: t['results'][1]['checks'][1].update(gathers=1),
                       lambda t: t['results'][4]['ppo'][0]['padding']['board'].update(live=1),
                       lambda t: t['results'][3].update(shuffle={}),
                       lambda t: t['results'][8].update(projected=1),
                       lambda t: t['results'][7].update(layout_s=0.),
                       lambda t: t['results'][3].update(ppo_s=[4., 5.]),
                       lambda t: t['results'].pop()):
            records = deepcopy(self.records)
            change(records[0][0]['trial'])
            with self.assertRaises(ValueError):
                report.analyze(records, self.header, self.ticks)


if __name__ == '__main__':
    unittest.main()
