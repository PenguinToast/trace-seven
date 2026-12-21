"""Use the existing synthetic signed pair to check the reusable handoff."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_stride_parents as fixture
from sustained_fork import Continuation, canonical, digest


class Fork(unittest.TestCase):
    def setUp(self):
        old = self.source = fixture.StrideParents()
        self.addCleanup(old.doCleanups)
        old.setUp()
        self.attempt = old.attempt
        self.proof = self.attempt/'relay.verified.json'
        self.proof.write_bytes(canonical(old.report))
        prior = fixture.stride
        self.fork = Continuation(plan=prior.PLAN, launch=prior.LAUNCH, manifest=prior.MANIFEST,
                                 worker=prior.WORKER, inputs=prior.INPUTS,
                                 origins=prior.ORIGINS, report=digest(self.proof.read_bytes()))

    def read(self):
        return self.fork.seal(self.attempt, fixture.previous, fixture.previous.plan.adapter, self.proof.name)

    def test_old_pair_identical_including_blobs_and_adam_ages(self):
        old = fixture.stride.seal(self.attempt)
        self.assertEqual(self.read(), old)
        raw, weights = old
        for job, pair in self.fork.decode(raw, digest(raw)).items():
            with self.assertRaisesRegex(ValueError, 'swapped'):
                self.fork.admit(pair['lane0'], job, 'lane0', weights[job]['lane1'])
        # A second fork must not rebind the existing one or historical reader.
        with patch.dict(fixture.stride.ORIGINS, {}, clear=True):
            self.assertEqual(self.read(), old)

    def test_refuse_unreviewed_or_nonreproducible_reports(self):
        with patch.dict(self.source.report, extra=True), self.assertRaisesRegex(ValueError, 'Changed parent report'):
            self.read()
        self.proof.write_bytes(self.proof.read_bytes()+b' ')
        with self.assertRaisesRegex(ValueError, 'Unreviewed terminal'):
            self.read()

    def test_refuse_even_one_reordered_stream_or_source(self):
        previous = fixture.previous.plan.adapter
        with patch.object(previous, 'SEEDS', dict(reversed(list(previous.SEEDS.items())))):
            with self.assertRaisesRegex(ValueError, 'device'):
                self.read()
        with patch.dict(self.source.signed, inputs='d'*64), self.assertRaisesRegex(ValueError, 'inputs'):
            self.read()
        with (self.attempt/'relay-a.tar.gz').open('ab') as stream:
            stream.write(b'x')
        with self.assertRaisesRegex(ValueError, 'archive'):
            self.read()
