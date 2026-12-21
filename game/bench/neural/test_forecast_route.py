"""E907. Only accept the two specified low-rate continuations after E900 closes."""
from io import BytesIO
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forecast_parents as parent
from forecast_parents import digest, LANES
import forecast_plan as plan
import stride_results as source


def assignment(seed, lane, workload):
    name, = [key for key, pair in source.SEEDS.items() if seed in pair]
    rate = source.plan.adapter.rate(name, LANES.index(lane))
    start = dict(checkpoint=digest(str(seed).encode()), adam_steps=300000+seed, rate=rate)
    return dict(seed=seed, parent=start, rate=rate, workload=workload)


class ForecastStart(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()/source.plan.TARGET.name
        self.attempt = root/'attempt-test'
        self.attempt.mkdir(parents=True)
        signed = dict(launch='b'*64, plan='a'*64)
        course = SimpleNamespace(assignment=assignment)
        self.enterContext(patch.multiple(source.plan, TARGET=root, PLAN=signed['plan'], LAUNCH=signed['launch'],
                          _sealed=lambda _: (signed, course, {'native.py': parent.WORKER})))
        self.report = dict(games=414720, devices=[])
        self.verify = self.enterContext(patch.object(source, 'report', return_value=self.report))
        self.log = self.attempt/'campaign.log'
        lines = ['dual plan '+root.name+' '+signed['launch'], 'attempt attempt-test']
        for i, name in enumerate(source.SEEDS):
            path = self.attempt/(name+'.tar.gz')
            stats, endpoints = {}, {}
            with tarfile.open(path, 'w:gz') as out:
                for slot, lane in enumerate(LANES):
                    seed = source.SEEDS[name][slot]
                    origin = assignment(seed, lane, source.WORKLOADS[f'{name}-{slot}'])
                    stats[lane] = dict(seed=seed, parent=origin['parent']['checkpoint'], steps=400000+seed,
                                       rate=origin['rate'], updates=240, games=103680, epochs=2)
                    data = (name+lane).encode()
                    member = tarfile.TarInfo(f'.neural/{name}/{lane}/0239.pt')
                    member.size = len(data)
                    out.addfile(member, BytesIO(data))
                    endpoints[lane] = digest(data)
            archive = digest(path.read_bytes())
            self.report['devices'].append(dict(job=name, slot=i, games=207360, archive=archive,
                                               training=stats, endpoints=endpoints))
            lines.append(f'{name} completed 10 480 {archive} terminal')
        self.log.write_text('\n'.join(lines)+'\n')

    def test_distinct_parents_with_identical_arms_and_opposite_orders(self):
        raw, weights = parent.seal(self.attempt)
        self.assertEqual(weights, {'forecast-a': b'stride-alane0', 'forecast-b': b'stride-blane1'})
        course = plan.adapter.Course(raw, digest(raw))
        for name, seeds in plan.SEEDS.items():
            records = [course.assignment(seed, LANES[slot], plan.WORKLOADS[f'{name}-{slot}'])
                       for slot, seed in enumerate(seeds)]
            expected = ('probe', 'shared') if name == 'forecast-a' else ('shared', 'probe')
            self.assertEqual(tuple(record.pop('forecast') for record in records), expected)
            self.assertEqual(records[0], records[1])
            self.assertEqual(records[0]['parent']['checkpoint'], digest(weights[name]))
        with self.assertRaises(ValueError):
            parent.admit(course.parents['forecast-a'], 'forecast-a', weights['forecast-b'])

    def test_reject_partial_or_swapped_endpoints_and_replaced_archive(self):
        text = self.log.read_text()
        self.log.write_text(text.replace('stride-b completed', 'stride-b backed up'))
        with self.assertRaises(ValueError):
            parent.seal(self.attempt)
        self.verify.assert_not_called()
        self.log.write_text(text)
        device = self.report['devices'][1]
        for field in ('training', 'endpoints'):
            with patch.dict(device[field], lane1=device[field]['lane0']), self.assertRaises(ValueError):
                parent.seal(self.attempt)
        with (self.attempt/'stride-a.tar.gz').open('ab') as f:
            f.write(b'changed')
        with self.assertRaisesRegex(ValueError, 'Changed E900 archive'):
            parent.seal(self.attempt)
