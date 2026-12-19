"""Benchmark capture must retain the worker's observation protocol."""
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native
import pack_bench


def archive(root, version):
    source = root / 'source.pt'
    source.write_bytes(b'mock compact weights')
    args = dict(profile=f'manual-compact-{version}-pass', belief_mode='none',
                captions=True, forced_passes=True, live_ice=False, subroutines=False,
                audit_workers=12, reference=False, transfer=False, stream_audit=True,
                repair_mismatches=True, checkpoint=str(source), seed=17, batch=1024,
                checkpoint_sha256=hashlib.sha256(source.read_bytes()).hexdigest(),
                runtime='bun', exe='fixture', epochs=2, length=16, lr=.000003,
                pinned_readback=True, packed_rollout=True, bf16=True)
    schedule = dict(games=3, parallel=3, pairs=[[i, i] for i in range(3)],
                    captions=True, forced_passes=True, live_ice=True, subroutines=True)
    if version >= 6:
        args.update(run_history=version == 6, corp_text=version == 7)
        schedule.update(run_history=True)
    if version == 7:
        schedule.update(corp_text=True)
    if version >= 8:
        args.update(access_links=True)
        schedule.update(access_links=True)
    if version >= 9:
        args.update(current_links=True)
        schedule.update(current_links=True)
    if version == 10:
        args.update(structured_runs=True)
        schedule.update(structured_runs=True)
    return args, schedule


def write(root, args, schedule):
    (root / 'args.json').write_text(json.dumps(args), encoding='utf8')
    (root / '0000.json').write_text(json.dumps(schedule), encoding='utf8')


class ArchiveProfileTest(unittest.TestCase):
    def test_capture_retains_old_captions_runner_history_and_implied_corp_history(self):
        for version in (5, 6, 7, 8, 9, 10):
            with self.subTest(version=version), TemporaryDirectory() as folder:
                root = Path(folder)
                args, schedule = archive(root, version)
                write(root, args, schedule)
                opts = SimpleNamespace(run=root, iteration=0, games=2, epochs=None, audit_workers=None,
                                       runtime=None, device='cpu', exe=None)

                def audited(config):
                    batch = json.loads(config.workload.read_bytes())
                    self.assertEqual(batch, dict(schedule, games=2, parallel=2, pairs=schedule['pairs'][:2]))
                    self.assertEqual(config.parallel, 2)
                    self.assertEqual(config.audit_workers, 2)
                    self.assertTrue(config.packed_rollout)
                    self.assertFalse(config.pinned_readback or config.bf16 or config.cuda_graphs)
                    self.assertEqual((config.run_history, config.corp_text), (version >= 6, version == 7))
                    with patch.object(native, 'schema', return_value={'version': 2}):
                        spec = native.manual_schema(config.runtime, config.forced_passes,
                                                    True, True, True, config.run_history, config.corp_text,
                                                    getattr(config, 'access_links', False),
                                                    getattr(config, 'current_links', False),
                                                    getattr(config, 'structured_runs', False))
                    self.assertEqual(spec['profile'], args['profile'])
                    config.output.mkdir()
                    (config.output / '0000.audit.json').write_bytes(b'{}')
                    native.epoch(Mock(), Mock(), [None] * 4, config, None, rl=True, resident=None)

                with patch.object(native, 'run', side_effect=audited), patch.object(
                        pack_bench, 'state_digest', return_value='fixture'), patch.object(pack_bench, 'emit'):
                    _, _, _, config = pack_bench.capture(opts)
                self.assertEqual(config.epochs, 2)
                self.assertEqual(json.loads((root / '0000.json').read_bytes()), schedule)

    def test_rejects_conflicting_or_incomplete_profile_before_starting(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            for version, flags, worker in (
                (5, {}, dict(run_history=True)),
                (5, dict(captions=False), {}),
                (5, {}, dict(subroutines=False)),
                (6, dict(run_history=False), {}),
                (6, {}, dict(run_history=1)),
                (6, dict(forced_passes=False), {}),
                (6, dict(transfer=True), {}),
                (7, {}, dict(corp_text=False)),
                (7, {}, dict(run_history=False)),
                (7, dict(corp_text='yes'), {}),
                (7, dict(repair_mismatches=False), {}),
                (8, dict(corp_text=True), {}),
                (8, {}, dict(access_links=False)),
                (8, {}, dict(run_history=False)),
                (8, {}, dict(corp_text=True)),
                (8, {}, dict(current_links=True)),
                (9, {}, dict(access_links=False)),
                (9, {}, dict(current_links=False)),
                (9, dict(access_links=False), {}),
                (9, {}, dict(structured_runs=True)),
                (10, {}, dict(structured_runs=False)),
                (10, dict(structured_runs=1), {}),
            ):
                args, schedule = archive(root, version)
                write(root, args | flags, schedule | worker)
                with self.subTest(version=version, flags=flags, worker=worker), self.assertRaises(ValueError):
                    pack_bench.archived_round(root, 0)
