"""Exercise Windows-size pipe writes, short reads and worker remapping on CPU."""
import io
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import unittest

import numpy as np

HERE = Path(__file__).resolve().parent
BUN = os.getenv('BUN') or shutil.which('bun')
sys.path.insert(0, str(HERE))
from wire import read_reply, words


def example(command, binary):
    # Include every byte value, CRLF, empty labels, a payload larger than
    # the pipe buffer, a mixed reply and a terminal reply with no requests.
    source = """
        import { writeReply } from './wire.ts'
        const binary = BINARY
        const row = Buffer.alloc(1024 * 1024 + 2)
        for (let i = 0; i < row.length; i++) row[i] = i & 255
        const tail = Buffer.from([255, 255, 13, 10, 0, 128, 255, 127])
        writeReply(binary, [{ i: 0, pilot: 'past', side: 'runner', row }], [])
        writeReply(binary, [{ i: 2, pilot: 'net', side: 'corp', row: tail }], [
          { i: 0, winner: 'runner', steps: 7, targets: { corp: Buffer.alloc(0), runner: tail } },
          { i: 1, steps: 500 }
        ])
        writeReply(binary, [], [{ i: 2, winner: 'corp', steps: 8, targets: { corp: row, runner: tail } }])
    """.replace('BINARY', 'true' if binary else 'false')
    return subprocess.check_output([*command, '--eval', source], cwd=HERE, timeout=30)


class Fragmented(io.BytesIO):
    def read(self, size=-1):
        return super().read(min(size, 3 if size < 16 else 4093))


class WireTest(unittest.TestCase):
    def test_registration_frame_requires_the_correct_job_and_preserves_unknown_labels(self):
        def piece(card, zone):
            return struct.pack('<5h', card, zone, 0, 0, 2) + bytes(54)

        def frame(job, body, seat=0):
            header = struct.pack('<5h', 3, 1, -1, 0, seat) + bytes(94)
            row = header + body + bytes(72)
            data = struct.pack('<IIIIH', 1, 0, job, len(row), seat) + row
            return Fragmented(struct.pack('<I4s', len(data), b'NRW2') + data)

        prefix = piece(1, 1) + piece(7, 2)
        identity = piece(3, 3)
        cache = {}
        first = read_reply(frame(0, prefix + identity), True, cache)['batch'][0]['row']
        next_row = read_reply(frame(0, identity, 1), True, cache)['batch'][0]['row']
        self.assertEqual(first[104:], next_row[104:])
        self.assertEqual(next_row[104:232], prefix)
        self.assertEqual(next_row[-6:], b'\xff' * 6)
        self.assertEqual(words(next_row)[4], 1)
        # Reject a raw stream switch, a missing or repeated prefix,
        # an absent Runner list and a non-registration counter in a prefix.
        invalid = [(frame(0, prefix + identity), None), (frame(1, identity), cache),
                   (frame(0, prefix + identity), cache), (frame(2, piece(1, 1)*2 + identity), cache),
                   (frame(3, prefix[:-1] + b'\x01' + identity), cache)]
        for stream, registrations in invalid:
            with self.assertRaises(ValueError):
                read_reply(stream, True, registrations)
        meta = b'[{"i":0}]'
        read_reply(Fragmented(struct.pack('<I4sII', 8+len(meta), b'NRW2', 0, len(meta)) + meta), True, cache)
        self.assertFalse(cache)
        with self.assertRaises(ValueError):
            read_reply(frame(0, identity), True, cache)

    def test_prefix_rejects_a_compact_pilot_or_foreign_simulator_even_at_v2(self):
        from arena import play
        from test_arena import Counter
        config = dict(pool='starter', seed='wire', binary=True, registrationPrefix=True,
                      parallel=1, maxSteps=1200)
        jobs = [dict(index=0, corp='net', runner='past')]
        full = Counter(dict(version=2))
        compact = Counter(dict(version=2, profile='manual-compact-2'))
        with self.assertRaisesRegex(ValueError, 'full v2 simulator'):
            play(config, jobs, dict(net=full, past=compact), sample=True)
        with self.assertRaisesRegex(ValueError, 'full v2 simulator'):
            play(config, jobs, dict(net=full, past=full), sample=True, simulator=object())

    def test_prefix_preserves_ppo_rows_across_workers_and_consecutive_rollouts(self):
        import torch
        from arena import play
        from model import schema
        from test_arena import Counter
        from workers import WorkerPool
        torch.manual_seed(31)
        torch.set_num_threads(1)
        spec = schema(2)
        pilots = dict(net=Counter(spec), past=Counter(spec))
        config = dict(pool='varied', seed='prefix-ppo', binary=True, supervise=True,
                      headless=True, selective=True, workers=2, parallel=3, maxSteps=3000)
        for runtime in ['node'] + ([BUN] if BUN else []):
            with self.subTest(runtime=runtime), WorkerPool() as pool:
                # Each command and each process starts with local job zero.
                # A practice deal can replace the normally scheduled decks.
                for start in (7, 54):
                    jobs = [dict(index=start, corp='net', runner='net'),
                            dict(index=start+1, corp='past', runner='net', practice=True),
                            dict(index=start+2, corp='net', runner='past')]
                    def rollout(prefix):
                        return play(dict(config, runtime=runtime, registrationPrefix=prefix), jobs, pilots,
                                    sample=True, record=True, pool=pool)
                    result, reference = rollout(False)
                    actual, traces = rollout(True)
                    self.assertEqual(result, actual)
                    self.assertEqual(len(traces), 4)
                    for left, right in zip(reference, traces, strict=True):
                        for (a, *old), (b, *new) in zip(left, right, strict=True):
                            self.assertEqual(a.tobytes(), b.tobytes())
                            self.assertEqual(old[:2], new[:2])
                            np.testing.assert_array_equal(old[2], new[2])
                            self.assertTrue(np.any(b[-b[0]:] >= 0))

    def test_raw_frames_preserve_signed_words_and_result_boundaries(self):
        node = ['node', '--experimental-strip-types', '--input-type=module']
        commands = [node]
        if BUN:
            commands.append([BUN, '--no-env-file'])
        for command in commands:
            with self.subTest(command=command[0]):
                data = example(command, True)
                binary = Fragmented(data)
                text = io.BytesIO(example(command, False))
                for _ in range(3):
                    raw, encoded = read_reply(binary, True), read_reply(text, False)
                    for reply in (raw, encoded):
                        for request in reply['batch']:
                            request['row'] = words(request['row']).tobytes()
                        for result in reply['results']:
                            if 'targets' in result:
                                result['targets'] = {k: words(v).tobytes() for k, v in result['targets'].items()}
                    self.assertEqual(raw, encoded)
                self.assertEqual(raw['results'][0]['targets']['runner'], bytes([255, 255, 13, 10, 0, 128, 255, 127]))
                self.assertIsNone(read_reply(binary, True))
                self.assertIsNone(read_reply(text, False))
                for broken in (data[:6], data[:120]):
                    with self.assertRaises(EOFError):
                        read_reply(io.BytesIO(broken), True)
                with self.assertRaises(ValueError):
                    read_reply(io.BytesIO(b'not JSON'), True)

    def test_binary_workers_match_json_history_including_supervision(self):
        import torch
        from arena import play
        from model import schema
        from test_arena import Counter
        torch.manual_seed(23)
        torch.set_num_threads(1)
        spec = schema(2)
        pilots = dict(net=Counter(spec), past=Counter(spec))
        config = dict(pool='starter', seed='wire-test', parallel=4, maxSteps=1200, supervise=True)
        jobs = [dict(index=12, corp='net', runner='net'), dict(index=8, corp='net', runner='past'),
                dict(index=12, corp='past', runner='net'), dict(index=21, corp='medium', runner='medium')]
        reference, history = play(dict(config, binary=False), jobs, pilots, sample=True, record=True)
        results, traces = play(dict(config, binary=True, workers=2, runtime=BUN or 'node'),
                               jobs, pilots, sample=True, record=True)
        self.assertEqual(reference, results)
        self.assertEqual([r['i'] for r in results], list(range(len(jobs))))
        self.assertEqual(len(history), 4)
        for left, right in zip(history, traces, strict=True):
            for (a, *_), (b, *_) in zip(left, right, strict=True):
                self.assertEqual(a.tobytes(), b.tobytes())
                self.assertTrue(np.any(b[-b[0]:] >= 0))


if __name__ == '__main__':
    unittest.main()
