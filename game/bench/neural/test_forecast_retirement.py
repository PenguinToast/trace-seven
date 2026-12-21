"""E907. Verify tape scope and require the staged private E900 inventory."""
import base64
from hashlib import sha256
import json
import lzma
from pathlib import Path
import shlex
import sys
import unittest
from unittest.mock import patch
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retire_inputs
import retire_tapes
import stream_space as space
import stride_plan as source
import test_circuit_retirement as fixture


class Retention(unittest.TestCase):
    def test_tape_allowlist_tracks_only_the_stride_pair(self):
        self.enterContext(patch.object(fixture, 'plan', source))
        self.enterContext(patch.object(source, 'PLAN', '3'*64))
        fixture.CircuitRetirement.setUp(self)
        fixture.CircuitRetirement.test_full_window_includes_only_committed_repairs(self)
        self.assertEqual(retire_tapes._protocol(self.root.name, self.launch).seeds, source.SEEDS)
        pins = {path: self.parents[name][lane]['checkpoint'] for name, lane, path in source.paths()}
        jobs, lanes = source.jobs(), [[k] for k in source.SEEDS]
        read = retire_inputs._training_inputs
        self.assertEqual(read(self.root, self.launch, jobs, lanes, pins | {'.neural/stride-b/x.pt': 'a'*64}), pins)
        with self.assertRaises(ValueError):
            read(self.root, self.launch, jobs[::-1], lanes, pins)

    def test_oversize_transfer_keeps_every_original_path_and_digest(self):
        tree = {f'engine/source/{n}.ts': sha256(str(n).encode()).hexdigest() for n in range(655)}
        files = {'.neural/bounded-ab-source/'+k: v for k, v in tree.items()}
        files.update({'.neural/referee-source/'+k: v for k, v in list(tree.items())[:507]})
        payload = ['b'*64, [['stride-a'], ['stride-b']], files, 'a'*64, False, 'c'*64]
        self.assertGreater(len(base64.b64encode(zlib.compress(json.dumps(payload).encode()))), 60000)
        command = retire_inputs._command(payload)
        self.assertLessEqual(len(command), 60000)
        line = shlex.split(command)[-1].splitlines()[-1]
        self.assertTrue(line.endswith(', lzma.decompress)'))
        self.assertEqual(json.loads(lzma.decompress(base64.b64decode(line.split("'")[1]))), payload)

    def test_both_private_copies_required_even_when_byte_total_matches(self):
        def preview(files, size):
            row = dict(files=files, bytes=size, missing=0)
            return dict(launch=source.LAUNCH, committed=False, seed=False,
                        slots={'0': dict(row), '1': dict(row)}, total_bytes=2*size)

        counts = 2*retire_tapes.BATCH*len(retire_tapes.SUFFIXES)  # two learners per slot
        parts = [preview(counts, 500) for _ in range(source.ROUNDS//retire_tapes.BATCH)]
        tapes = dict(launch=source.LAUNCH, committed=False, batches=parts,
                     files=2*counts*len(parts), total_bytes=1000*len(parts))
        inputs = preview(1174, 518_174_457)
        records = dict(inputs=inputs, tapes=tapes)
        space.inventory(records, source)
        for key, change in [('files', 1), ('bytes', 1)]:
            with self.subTest(key=key), self.assertRaisesRegex(RuntimeError, 'training input copies'):
                slots = inputs['slots']
                with patch.dict(slots['0'], {key: slots['0'][key]+change}), \
                        patch.dict(slots['1'], {key: slots['1'][key]-change}):
                    space.inventory(records, source)
        with patch.dict(inputs, seed=True), self.assertRaisesRegex(RuntimeError, 'training input copies'):
            space.inventory(records, source)

    def test_preview_cannot_authorize_a_future_handoff(self):
        folder = Path(space.FORECAST)/'attempt-preview'
        with patch.object(space, 'STRIDE_ATTEMPT', None), self.assertRaisesRegex(RuntimeError, 'E900 inventory'):
            space.scope(folder, 'a'*64, Path('before'), Path('lease'), 123)
        self.assertEqual(space.upload_limit(space.FORECAST)+space.LIVE_BYTES, 9_000_000_000)
