"""Crossover assignment and per-process frame pipe isolation."""
from contextlib import contextmanager
import os
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from circuit_gate import ReceiveClock, capacity, large_pipe


class Frames(unittest.TestCase):
    def test_complementary_eight_update_blocks(self):
        self.assertFalse(any(large_pipe(g, i) for g in (0, 1) for i in range(16)))
        for device in (0, 1):
            values = [large_pipe(device, i) for i in range(16, 240)]
            self.assertEqual(sum(values), 112)
            self.assertEqual(values, [v != bool(device) for v in [False, True, True, False]
                                      for _ in range(8)]*7)
        with self.assertRaises(ValueError):
            large_pipe(0, 240)

    def test_host_refusal_preserves_actual_size(self):
        def control(fd, cmd, *args):
            if cmd == 2:
                raise PermissionError(1, 'Not allowed')
            return 65536
        fake = SimpleNamespace(fcntl=control, F_GETPIPE_SZ=1, F_SETPIPE_SZ=2)
        with patch.dict('sys.modules', fcntl=fake):
            record = capacity(SimpleNamespace(fileno=lambda: 3), 1 << 20)
            self.assertEqual(record, dict(before=65536, after=65536, request=1 << 20, error=1))

    @unittest.skipUnless(sys.platform == 'linux', 'Linux pipe geometry')
    def test_observation_pipe_keeps_queued_bytes_and_restores_driver(self):
        class Manual:
            @contextmanager
            def __call__(self):
                r, w = os.pipe()
                with os.fdopen(r, 'rb') as pipe, os.fdopen(w, 'wb') as producer:
                    producer.write(b'x'*16+b'b'*4)
                    producer.flush()
                    yield SimpleNamespace(process=SimpleNamespace(stdout=pipe), on_complete=None,
                                          _requests=lambda data: data, drain_hashes=lambda: None)
        for sampled in (True, False):
            simulator = Manual()
            clock = ReceiveClock()
            with clock.watch(simulator, sampled=sampled, request=1 << 20), simulator() as driver:
                pipe = driver.process.stdout
                self.assertEqual(pipe.read(16), b'x'*16)
                self.assertEqual(driver._requests(pipe.read(4)), b'b'*4)
                self.assertGreaterEqual(clock.capacity['after'], clock.capacity['before'])
                self.assertEqual(clock.stats.get('bytes'), 20 if sampled else None)
            self.assertTrue(pipe.closed)


if __name__ == '__main__':
    unittest.main()
