"""Every prefix is tentative until all deals are checked and all cursors closed."""
from io import BytesIO
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

from bench_chunk_audit import dispatch
from native import Driver, arguments, run
from native_audit import AuditWorkers, ChunkAudit, staggered_offsets


WORKER = """
import hashlib, json, sys
generation, checked, partial = 0, 0, {}
for line in sys.stdin:
    msg = json.loads(line)
    if 'open' in msg:
        assert '--chunks' in sys.argv and msg['open'] == generation+1
        generation += 1
        checked, partial = 0, {}
        raw = open(msg['workload'], 'rb').read()
        row = dict(opened=generation, schedule=hashlib.sha256(raw).hexdigest())
    elif 'seal' in msg:
        assert not partial and msg['seal'] == generation
        row = dict(sealed=generation, checked=checked)
    else:
        deal = msg['deal']
        tape = partial.pop(deal, [])
        if generation:
            assert msg['generation'] == generation and msg['offset'] == len(tape)
        if 'retire' in msg:
            assert tape
            row = dict(retired=deal, offset=len(tape)+int(MODE == 'bad retire'))
        else:
            tape.extend(msg['choices'])
            if msg['complete']:
                checked += 1
                row = dict(deal=deal, winner='corp', digest=str(tape), steps=len(tape), passes=0)
                if generation and tape[0] == 7:
                    row = dict(deal=deal, mismatch=0)
            else:
                partial[deal] = tape
                row = dict(deal=False if MODE == 'bad id' else deal, offset=len(tape))
    print(json.dumps(row), flush=True)
"""


class PrefixTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = Path(folder.name) / 'workload.json'
        self.file.write_text('{"games":3}')
        self.tapes = [[1, 2, 0, 0], [2], [3, 3, 3]]
        self.results = [dict(i=i, steps=len(t), winner='corp') for i, t in enumerate(self.tapes)]
        self.digests = [str(t) for t in self.tapes]
        self.inputs = self.results, self.tapes, self.digests

    def worker(self, mode='ok'):
        script = f'MODE = {mode!r}\n' + WORKER
        return patch('native_audit.sim_command', return_value=[sys.executable, '-u', '-c', script, 'sim.ts'])

    def audit(self, workers, repair=False):
        return ChunkAudit(self.file, 'node', 2, session=workers, chunk_size=2, report_mismatch=repair)

    def submit(self, stream):
        stream.progress(0, self.tapes[0][:2])
        stream.submit(1, self.tapes[1])
        stream.progress(2, self.tapes[2][:2])
        stream.progress(0, self.tapes[0])
        for i in (2, 0):
            stream.submit(i, self.tapes[i])

    def test_shared_worker_interleaves_cursors_and_empty_seal_across_rounds(self):
        with self.worker(), AuditWorkers() as workers:
            for _ in range(2):
                with self.audit(workers) as stream:
                    self.submit(stream)
                    rows = stream.finish(*self.inputs)
                    self.assertEqual([row['digest'] for row in rows], self.digests)

    def test_staggered_skips_preserve_all_choices_and_pin_only_live_cursors(self):
        self.tapes[:] = [[i, *([1] * 418)] for i in range(3)]
        for i, tape in enumerate(self.tapes):
            self.results[i]['steps'] = len(tape)
            self.digests[i] = str(tape)
        with self.worker(), AuditWorkers() as workers, ChunkAudit(
                self.file, 'node', 2, session=workers, chunk_size=128, staggered=True) as audit:
            for deal, tape in enumerate(self.tapes):
                # First only, second only, neither. The second child always
                # owns any actual prefix. A different child is idle at seal.
                for i, n in enumerate(staggered_offsets(deal)):
                    def depth(proc):
                        return 0 if i == deal and proc is audit._processes[1] else 2
                    with patch.object(audit, '_depth', side_effect=depth):
                        audit.progress(deal, tape[:n])
                self.assertEqual(deal in audit._assigned, deal < 2)
                with patch.object(audit, '_depth', return_value=0):
                    audit.submit(deal, tape)
            self.assertEqual((audit.staggered_sent, audit.staggered_offered), (2, 6))
            rows = audit.finish(*self.inputs)
            self.assertEqual([row['digest'] for row in rows], self.digests)

    def test_staggered_driver_uses_global_deal_and_rejects_repeated_offers(self):
        d = Driver(SimpleNamespace(stdin=BytesIO()), [dict(index=17)], 1,
                   chunks=Mock(chunk_size=128, staggered=True), shadow=True)
        sizes = []
        d.chunks.progress.side_effect = lambda deal, tape: sizes.append((deal, len(tape)))
        for _ in range(512):
            d.pending.append((0, 1))
            d.send(0, [0])
        self.assertEqual(sizes, [(17, 154), (17, 346)])
        with self.worker(), self.assertRaisesRegex(ValueError, 'Out-of-order'):
            with AuditWorkers() as workers, ChunkAudit(
                    self.file, 'node', 2, session=workers, chunk_size=128, staggered=True) as audit:
                with patch.object(audit, '_depth', return_value=2):
                    audit.progress(0, [0]*128)
                    audit.progress(0, [0]*128)

    def test_retirement_and_early_dispute_require_full_independent_replacements(self):
        with self.worker(), AuditWorkers() as workers, self.audit(workers, True) as stream:
            stream.progress(0, [7, 1])
            stream.progress(2, [7, 1])
            stream.submit(1, self.tapes[1])
            self.tapes[0] = [7, 1, 1]
            stream.submit(0, self.tapes[0])
            self.results[2]['winner'] = None

            def repair(disputed):
                self.assertEqual(disputed, {0: dict(deal=0, mismatch=0)})
                self.tapes[0] = [1, 2, 0, 0]
                self.results[2]['winner'] = 'corp'

            rows = stream.finish(*self.inputs, repair=repair, retired=[2])
            self.assertEqual([row['digest'] for row in rows], self.digests)

    def test_changed_prefix_or_offset_fails_before_acceptance(self):
        for error in ('prefix changed', 'Out-of-order'):
            with self.subTest(error=error), self.worker(), self.assertRaisesRegex(ValueError, error):
                with AuditWorkers() as workers, self.audit(workers) as stream:
                    stream.progress(0, [1, 2])
                    if error == 'Out-of-order':
                        stream.progress(0, [1, 2])
                    stream.submit(0, [1, 3, 0, 0])

    def test_wrong_prefix_or_retirement_ack_invalidates_even_a_repairable_batch(self):
        for mode in ('bad id', 'bad retire'):
            with self.subTest(mode=mode), self.worker(mode), self.assertRaisesRegex(ValueError, 'acknowledgement'):
                with AuditWorkers() as workers, self.audit(workers, True) as stream:
                    stream.progress(0, [1, 2])
                    stream.submit(1, self.tapes[1])
                    stream.submit(2, self.tapes[2])
                    self.results[0]['winner'] = None
                    stream.finish(*self.inputs, repair=lambda _: self.fail('invalid evidence'), retired=[0])

    def test_driver_emits_only_validated_choice_boundaries_under_global_deal_id(self):
        proc = SimpleNamespace(stdin=BytesIO())
        audit = Mock(chunk_size=2)
        d = Driver(proc, [dict(index=17)], 1, chunks=audit, shadow=True)
        d.pending.append((0, 3))
        d.send(0, [2])
        audit.progress.assert_not_called()
        d.pending.append((0, 1))
        with self.assertRaisesRegex(ValueError, 'Illegal'):
            d.send(0, [1])
        audit.progress.assert_not_called()
        d.send(0, [0])
        audit.progress.assert_called_once_with(17, [2, 0])

    def test_retries_cannot_reuse_a_partial_cursor(self):
        opts = arguments(['input', 'output', '--audit-workers', '2', '--stream-audit',
                          '--persistent-audit', '--repair-mismatches', '--audit-chunk', '2'])
        with self.assertRaisesRegex(ValueError, 'joint mismatch recovery'):
            run(opts)

    def test_dispatch_refills_first_vacant_slot_and_seals_after_the_last_move(self):
        self.assertEqual(dispatch(self.tapes, 2, 2), [
            (2, True, 1, 1), (4, False, 0, 2), (6, False, 2, 2),
            (8, False, 0, 4), (8, True, 0, 4), (8, True, 2, 3)])
