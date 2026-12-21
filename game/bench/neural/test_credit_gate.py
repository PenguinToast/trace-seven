"""Rehearse the credit-stage worker on the sealed CPU overlay and settled rows."""
from hashlib import sha256
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch


HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
SOURCE = Path('.neural/circuit-field-e851/.neural/bounded-ab-source/bench/neural')
STOCK = Path('.neural/compact-e807/compact_stream.dll')


class CreditGate(unittest.TestCase):
    @unittest.skipUnless(SOURCE.is_dir() and STOCK.is_file() and shutil.which('rustc'), 'Local E851 CPU fixtures')
    def test_credit_worker(self):
        # A separate process lets Windows release the temporary library before cleanup.
        import peak_fusion
        env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OPENBLAS_NUM_THREADS='1',
                   MKL_NUM_THREADS='1', OMP_NUM_THREADS='1', TRACE7_COMPACT_STREAM_LIBRARY=str(STOCK.resolve()))
        with TemporaryDirectory(prefix='credit-gate-') as tmp:
            path = peak_fusion.build(Path(tmp).resolve()/'fused', True)
            subprocess.run([sys.executable, '-IB', str(Path(__file__).resolve()), '--worker', str(path)],
                           env=env, check=True)


def rehearse(library):
    import torch
    import completed_gate
    import completed_overlay as overlay
    import credit_gate
    import credit_stage
    import descriptor_carry
    import duplex_worker
    import native
    import native_forward
    import stock_gate
    import stock_upload
    import streaming_resident as stream
    from test_completed_gate import JOBS, SPEC, Simulator, marker, module

    torch.set_num_threads(1)
    check = unittest.TestCase()
    check.assertFalse(torch.cuda.is_available())
    source = overlay.inject(*((SOURCE/name).read_bytes() for name in ('arena.py', 'stream_epoch.py')))
    arena, epoch = (module(k, source[overlay.PREFIX+k+'.py']) for k in ('arena', 'stream_epoch'))
    check.assertEqual(sha256(stream.LIBRARY.read_bytes()).hexdigest(), epoch.LIBRARIES['cpu'])
    pin = sha256(library.read_bytes()).hexdigest()
    base = completed_gate.Gate(JOBS)
    original, original_stage = descriptor_carry.Update, stream.stage
    pack = credit_stage.Builder.pack

    def forward(batch, **kw):
        n = len(batch)
        return torch.zeros(n, 2), torch.zeros(n), torch.zeros(n, 192), time.perf_counter()

    def indexed(simulator, play, args, kwargs):
        stats = dict(frames=4, rows=864, cold=0, dynamic=0, indexed=864, indexed_bytes=128, upload_bytes=128)
        return play(*args, simulator=simulator, **kwargs), stats

    def exercise(folder, mode, owners):
        index = 24 if mode == 'control' else 16
        lane = folder/JOBS[1]/'lane0'
        path = lane/f'{index:04d}.ready.json'
        info = dict(commands=[['workload', str(lane)]], smoke=False, serial=False, rounds=240, starts=[index]*2)
        queue = SimpleNamespace(read=lambda p: info if p.name == 'run.json' else marker(int(p.name[:4])),
                                receipt=Mock())
        args = SimpleNamespace(device='cpu', length=16, resident=True, pack_readout=False)
        config = dict(seed=8, version=2, maxSteps=5, parallel=384, profile=True)
        jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]

        def tracked(builder, *a, **kw):
            result = pack(builder, *a, **kw)
            builder.free = Mock(wraps=builder.free)
            owners.append((builder.free, result[0]))
            return result

        with (patch.dict(sys.modules, arena=arena, stream_epoch=epoch),
              patch.multiple(credit_gate, LIBRARY=library, PIN=pin),
              patch.object(credit_stage.Builder, 'pack', tracked),
              patch.object(stock_gate, 'primary', indexed),
              patch.object(stock_upload.Primary, 'requests', return_value=[]),
              patch.object(native_forward, 'Forward', return_value=SimpleNamespace(step=forward, upload_bytes=128)),
              patch.object(arena, 'print', Mock(), create=True),
              patch.object(epoch, 'library', return_value=stream.LIBRARY),
              patch.object(epoch, 'peaks', wraps=epoch.peaks) as peaks,
              patch.object(epoch.shared, 'Ordered'), patch.object(epoch, 'Streamed'),
              patch.object(completed_gate, 'overlap', return_value=False),
              base.install(folder, 0, queue), credit_gate.install(folder, 0, queue, 1)):
            phase = duplex_worker._Gate(folder, 0, info['starts'], False, time.monotonic()+15, None)
            phase.event('rollout')
            model = SimpleNamespace(spec=SPEC, train=Mock(), training=False, eval=Mock())
            results, histories = arena.play(config, jobs, {'net': model},
                                            True, True, simulator=Simulator(), packed_rollout=True)
            check.assertIsNone(arena.descriptor_done)
            check.assertEqual(len(histories), 864)
            with check.assertRaisesRegex(ValueError, 'Unverified descriptor'):
                stream.stage([], SPEC, 'cpu', stream.LIBRARY)
            if mode == 'abort':
                raise RuntimeError('referee stopped')
            row = dict(log=marker(index)['log'])
            if mode == 'repair':
                retry = Simulator()
                retry.shadow, retry.reference, retry.retry = False, True, [0]
                retry.frames = iter([((), 0, (0,))])
                arena.play(config, jobs[:1], {}, False, simulator=retry)
                replacement = histories[0][0]
                changed = replacement[0].copy()
                changed[9] = 12345
                histories[0][0] = (changed, *replacement[1:])
                row['log'][0]['replayed'] = [0]
            seqs, *_ = native._prepare_credit(results, histories, 432, False, None)
            cache, _ = epoch.prepare(args, seqs, SPEC, True, True)
            check.assertEqual(peaks.call_count, int(mode != 'join'))
            check.assertEqual(cache.ordered_peaks, [2, 1])
            check.assertEqual(cache.states[0, 5].item(), 12345 if mode == 'repair' else 0)
            queue.receipt(path, row)
            phase.event('saved')
        queue.receipt.assert_called_once()
        sent = queue.receipt.call_args.args[1]
        with patch.object(completed_gate, 'overlap', return_value=False):
            check.assertIs(base.verify_receipt(path, sent)['fallback'], mode == 'repair')
        check.assertIsNone(sent['completed'])
        evidence = sent['credit_stage']
        if mode == 'control':
            check.assertIsNone(evidence)
        else:
            check.assertEqual(set(evidence), {'library', 'submitted', 'joined', 'timing'})
            check.assertEqual(evidence['library'], pin)
            check.assertIs(evidence['submitted'], True)
            check.assertIs(evidence['joined'], mode == 'join')
            check.assertIsInstance(evidence['timing'], dict)

    for mode in ('join', 'abort', 'repair', 'control'):
        owners = []
        with TemporaryDirectory() as tmp:
            if mode == 'abort':
                with check.assertRaisesRegex(RuntimeError, 'referee stopped'):
                    exercise(Path(tmp), mode, owners)
            else:
                exercise(Path(tmp), mode, owners)
        check.assertEqual(len(owners), int(mode != 'control'))
        for release, handle in owners:
            release.assert_called_once_with(handle)
        check.assertIs(descriptor_carry.Update, original)
        check.assertIs(stream.stage, original_stage)
        print(f'CPU credit gate {mode} passed', flush=True)


if __name__ == '__main__':
    if sys.argv[1:2] == ['--worker']:
        rehearse(Path(sys.argv[2]))
    else:
        unittest.main()
