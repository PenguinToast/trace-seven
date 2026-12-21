"""E938. Incremental and terminal hash parity with a writable private PPO copy."""
from contextlib import ExitStack
from hashlib import sha256
from pathlib import Path
from struct import pack
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import frame_drain as trial


def run_cases(path):
    import numpy as np
    from compact_packet import Index
    from io import BytesIO
    assign = trial.assign(trial.prior.frozen())
    from test_native_frames import frame
    from test_offset_check import row

    decoder = Index(trial.reference.LIBRARY, 432, 384)
    api = trial.Library(path)
    check = unittest.TestCase()

    def batch(ids, prefix=False, damage=False):
        # The E819 decoder validates every real row and the 16-byte terminal.
        raw = [(i, row(k % 2)) for k, i in enumerate(ids)]
        header, body = frame(raw, [(100, 0, 2, 1)] if prefix else ())
        meta = decoder.rows(header, body)
        meta[:, 2] -= 8*int(prefix)
        if damage:
            meta[-1, 2] += 1
        meta.flags.writeable = False
        data = memoryview(body)[16*int(prefix):]
        item = trial.prior.Frame(data, meta, ids)
        return SimpleNamespace(_unhashed=item), raw, data, meta

    with ExitStack() as stack:
        bank = trial.Bank(api, stack)
        stored = SimpleNamespace(frames=[])
        refs = [sha256() for _ in range(3)]
        games = [trial.History(bank, i) for i in range(3)]
        for step, ids in enumerate(([0, 1], [2, 1], [1], [2, 1])):
            d, wire, data, entries = batch(ids, step == 1)
            bank.collect(d)
            check.assertFalse(d._unhashed)
            check.assertRaises(ValueError, bank.collect, d)
            check.assertRaises(ValueError, bank.retain, stored, data, entries.copy())
            observed = bank.retain(stored, data, entries)
            check.assertRaises(ValueError, bank.retain, stored, data, entries)
            block, meta, rows = stored.frames[-1]
            check.assertEqual(block.tobytes(), data.tobytes())
            np.testing.assert_array_equal(entries[:, :6], meta)
            check.assertFalse(meta.flags.writeable)
            check.assertIs(observed, rows)
            d.process = SimpleNamespace(stdin=BytesIO())
            d.trace = [[] for _ in range(3)]
            d.pending = [(i, 1) for i in ids]
            d.hashes, d._answers, d.chunks = games, bank.pending, None
            if step % 2 == 0:
                check.assertRaises(ValueError, assign, d, 0, [0]*len(ids)+[1])
                check.assertRaises(ValueError, assign, d, 0, [0]*(len(ids)-1)+[1])
            for (i, payload), r in zip(wire, rows, strict=True):
                refs[i].update(pack('<I', len(payload))+payload)
                check.assertEqual(games[i].digest(), refs[i].digest())
                check.assertEqual(r.tobytes(), payload)
                check.assertTrue(r.flags.writeable and np.shares_memory(r, block))
                r[2:4] = 0, -1
                action = pack('<I', 0 if step % 2 == 0 else i+step)
                if step % 2:
                    games[i].update(action)
                    check.assertRaises(ValueError, games[i].update, action)
                refs[i].update(action)
            if step % 2 == 0:
                assign(d, 0, [0]*len(ids))
                check.assertEqual(d.process.stdin.getvalue(), bytes(4*len(ids)))
                check.assertTrue(all(d.trace[i] == [0] for i in ids))
            # An ended game, a repeated read, a changed private copy and
            # delayed replies cannot perturb another active game's state.
            for i in range(3):
                check.assertEqual(games[i].digest(), refs[i].digest())
                check.assertEqual(games[i].digest(), refs[i].digest())
            check.assertEqual(data.tobytes(), b''.join(pack('<II', i, len(p)//2)+p for i, p in wire))
        check.assertEqual(stored.frames[0][1][:, 0].tolist(), [0, 1])
        check.assertRaises(ValueError, bank.collect, batch([0, 2], damage=True)[0])
        check.assertFalse(bank.valid)
        check.assertRaises(ValueError, games[0].digest)
        check.assertRaises(ValueError, bank.collect, batch([1])[0])
    check.assertRaises(ValueError, games[1].digest)


class TestFrameDrain(unittest.TestCase):
    def test_live_and_terminal_ownership(self):
        trial.reference.limit()
        with tempfile.TemporaryDirectory(prefix='trace7-drain-test-') as tmp:
            path = trial.build(tmp)
            subprocess.run([sys.executable, '-IB', __file__, '--check', path], check=True)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--check']:
        trial.reference.limit()
        run_cases(Path(sys.argv[2]))
    else:
        unittest.main()
