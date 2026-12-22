"""Reject missing cutoffs, label leaks and missing actions on the auxiliary wire."""
from hashlib import sha256
from io import BytesIO
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import json

import numpy as np

import fork_wire as w


def row(i, *, main, label=-1):
    data = np.zeros(52+33+72, '<i2')
    data[:9] = 1, 2, -1, 0, 1, 1, 6 if main else 5, 2, 0
    data[18], data[-1] = 1, label
    return w.ROW.pack(i, len(data))+data.tobytes()


def frame(rows, ends):
    payload = b''.join(ends+rows)
    return w.HEADER.pack(w.MAGIC, len(payload), len(rows), len(ends))+payload


class WireTest(unittest.TestCase):
    def test_parallel_verifier_retains_global_ordinals_and_rejects_one_bad_receipt(self):
        cuts = [dict(deal=i, root=1, end='bootstrap', steps=4, passes=1, choices=[0, 0, 0],
                     digest=sha256(bytes([i])).hexdigest()) for i in (1, 3, 4, 9, 15)]
        seen = []

        def run(command, *, input, **kwargs):
            self.assertEqual(command, ['bun', w.REFEREE, 'original', '--compact'])
            group = json.loads(input)
            seen.append([c['deal'] for c in group])
            answer = [dict(deal=c['deal'], root=1, end='bootstrap', steps=4, passes=1,
                           tick=3, digest=c['digest']) for c in group]
            if corrupt and any(a['deal'] == 9 for a in answer):
                answer[-1]['digest'] = '0'*64
            return SimpleNamespace(stdout=json.dumps(answer))

        with patch.object(w.subprocess, 'run', run):
            corrupt = False
            w.referee('original', cuts, workers=3, compact=True)
            self.assertCountEqual(seen, [[1, 9], [3, 15], [4]])
            corrupt = True
            with self.assertRaisesRegex(ValueError, 'disagreed'):
                w.referee('original', cuts, workers=3, compact=True)
            for bad in (cuts[::-1], [cuts[0], cuts[0]], []):
                with self.assertRaisesRegex(ValueError, 'schedule'):
                    w.referee('original', bad, workers=3, compact=True)

    def test_only_hashed_opt_in_retirements_without_predictions_can_be_restarted(self):
        origin = w.Prefix(3, (1,), 4, sha256(b'prefix'))
        attempted = origin.observed.copy()
        attempted.update((1).to_bytes(4, 'little'))
        stop = w.STOP.pack(3, 3, 2, 1, attempted.digest())
        with self.assertRaisesRegex(ValueError, 'finish'):
            w.decode(BytesIO(frame([], [stop])), {3})
        for status in (2, 3):
            bad = w.STOP.pack(3, status, w.POLICY_LIMIT, 0, bytes(32))
            with self.assertRaisesRegex(ValueError, 'finish'):
                w.decode(BytesIO(frame([], [bad])), {3}, recover=True)
        with self.assertRaisesRegex(ValueError, 'row'):
            w.decode(BytesIO(frame([row(3, main=False)], [stop])), {3}, recover=True)

        def run(data):
            child = SimpleNamespace(stdin=BytesIO(), stdout=BytesIO(frame([], [data])), wait=lambda **_: 0)
            return w.stream(child, [origin], [origin.packet()], lambda *_: self.fail('retired'),
                            recover=True)

        self.assertEqual(run(stop)[0]['end'], 'retired')
        for broken in [w.STOP.pack(3, 3, 2, 1, bytes(32)), w.STOP.pack(3, 3, 2, 0, attempted.digest())]:
            with self.assertRaisesRegex(ValueError, 'transcript mismatch'):
                run(broken)

    def test_rules_dispute_cannot_hide_an_invalid_receipt_or_repeat_on_reference(self):
        cut = dict(deal=3, root=7, end='runner', steps=13, passes=4, choices=[0]*9, digest='1'*64)
        item = dict(deal=3, mismatch=True, step=9)
        with patch.object(w.subprocess, 'run') as run:
            run.return_value.stdout = json.dumps([item])
            self.assertEqual(w.referee('work', [cut], report=True), {3: 9})
            with self.assertRaisesRegex(ValueError, 'disagreed'):
                w.referee('work', [cut])
            for bad in [[], [item, item], [dict(item, deal=4)], [dict(item, step=7)],
                        [dict(item, step=True)], [dict(item, outcome='corp')]]:
                run.return_value.stdout = json.dumps(bad)
                with self.assertRaises(ValueError):
                    w.referee('work', [cut], report=True)

    def test_final_observation_required_once_and_terminal_must_be_absent(self):
        done = w.STOP.pack(8, 2, 5, 1, bytes(32))
        term = w.STOP.pack(1, 1, 5, 1, bytes(32))
        last = row(8, main=True)
        live = row(1, main=False)
        rows, stops = w.decode(BytesIO(frame([last], [term, done])), {1, 8})
        self.assertEqual([r['i'] for r in rows], [8])
        self.assertEqual(stops[1]['end'], 'runner')
        for r, e in [([], [term, done]), ([last, live], [term, done]), ([last, last], [done]),
                     ([live, row(8, main=True, label=0)], [done]), ([last], [done, done])]:
            with self.assertRaises(ValueError):
                w.decode(BytesIO(frame(r, e)), {1, 8})

    def test_reject_premature_bootstrap_and_digest_mismatch_before_prediction(self):
        origin = w.Prefix(3, (1,), 4, sha256(b'prefix'))
        for main, outcome in [(False, 2), (True, None), (True, 2)]:
            stops = [] if outcome is None else [w.STOP.pack(3, outcome, 1, 0, bytes(32))]
            child = SimpleNamespace(stdout=BytesIO(frame([row(3, main=main)], stops)))
            with self.assertRaises(ValueError):
                w.stream(child, [origin], [origin.packet()], lambda *_: self.fail('Unverified cutoff'))

    def test_invalid_suffix_answer_never_written(self):
        origin = w.Prefix(3, (1,), 4, sha256(b'prefix'))
        for bad in [{}, {3: -1}, {3: 2}, {3: True}, {2: 0}]:
            child = SimpleNamespace(stdout=BytesIO(frame([row(3, main=False)], [])), stdin=BytesIO())
            with self.assertRaises(ValueError):
                w.stream(child, [origin], [origin.packet()], lambda *_: bad)
            self.assertEqual(child.stdin.getvalue(), b'')


if __name__ == '__main__':
    unittest.main()
