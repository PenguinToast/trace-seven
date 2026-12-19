"""E542 continuation provenance on inert archive members and synthetic receipts."""
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import span_parents as span
from test_dual_pair_report import write_tar
import warm_rate
import warm_results


class SpanParents(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory())).resolve()
        self.enterContext(patch.object(span, 'ROOT', self.root))
        self.attempt = self.root/'attempt-test'
        self.attempt.mkdir()

    def test_standard_lane_and_both_digests_checked_each_time(self):
        for name, pin in span.PARENTS.items():
            job = pin['job']
            path = self.attempt/(job+'.tar.gz')
            standard = f".neural/{job}/lane{pin['lane']}/0039.pt"
            lower = f".neural/{job}/lane{1-pin['lane']}/0039.pt"
            seal = write_tar(path, {lower: b'lower', standard: b'standard'})
            with patch.dict(pin, archive=seal, checkpoint=sha256(b'standard').hexdigest()):
                self.assertEqual(span.parent_bytes(name), b'standard')
                changed = write_tar(path, {standard: b'lower', lower: b'standard'})
                with self.assertRaisesRegex(ValueError, 'terminal archive'):
                    span.parent_bytes(name)
                pin['archive'] = changed
                with self.assertRaisesRegex(ValueError, 'checkpoint digest'):
                    span.parent_bytes(name)

    def test_both_proofs_share_one_read_and_preserve_optimizer_age(self):
        devices = []
        for pin in span.PARENTS.values():
            lane = 'lane'+str(pin['lane'])
            parent = warm_rate.PARENTS[pin['seed']]
            steps = pin['adam_steps']
            control = dict(lane=lane, rate=3e-6, adam_steps={'40': steps})
            devices.append(dict(job=pin['job'], seeds=(pin['seed'],)*2, archive=pin['archive'],
                                initial=parent['checkpoint'], endpoints={lane: pin['checkpoint']},
                                window=dict(measured={lane+'/0039.pt': pin['checkpoint']}),
                                training={lane: dict(games=17280, updates=40, epochs=2)},
                                coverage={lane: dict(backward=steps-parent['adam_steps'])},
                                detail=dict(parent=parent, training=dict(control=control))))
        reader = self.enterContext(patch.object(warm_results, 'report', return_value=dict(devices=devices)))
        self.assertEqual(span.report(), span.PARENTS)
        reader.assert_called_once_with(self.attempt)
        for field, change in ((devices[0]['coverage']['lane0'], dict(backward=15511)),
                              (devices[1]['detail']['training']['control'], dict(rate=1.5e-6)),
                              (devices[1]['window']['measured'], {'lane1/0039.pt': '0'*64})):
            with patch.dict(field, change), self.assertRaisesRegex(ValueError, 'standard-rate'):
                span.report()


if __name__ == '__main__':
    unittest.main()
