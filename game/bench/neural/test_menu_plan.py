"""Exercise the disposable E300 paired harness without a worker or GPU."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import sys
import tempfile
from types import ModuleType, SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_meter import Meter, TIMERS
import menu_plan
import prefill_plan


class MenuPlanTest(unittest.TestCase):
    def setUp(self):
        old = prefill_plan.scripts()[menu_plan.PREFIX + 'submission_bench.py']
        self.harness = ModuleType('paired_menu')
        self.harness.__file__ = str(Path(__file__).with_name('submission_bench.py'))
        exec(compile(menu_plan.harness(old), self.harness.__file__, 'exec'), vars(self.harness))
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.workload = Path(tmp.name) / 'workload.json'
        self.rounds = [dict(games=1, parallel=1, pairs=[[{}, {}]], seed=str(i)) for i in range(2)]
        self.workload.write_text(json.dumps(dict(rounds=self.rounds)))

    def trial(self, order, corrupt=None, *, referee=False, socket=False, early=False):
        output = self.workload.parent / (corrupt or order)
        label = 'early' if early else 'socket' if socket else 'referee' if referee else 'menu'
        worker = 'menu_pointer.py' if label == 'menu' else f'{label}_bench.py'
        args = self.harness.arguments([str(self.workload), str(output), '--lane', 'scratch',
                                       '--exe', __file__, '--checkpoint', __file__, '--parallel', '1',
                                       '--seed', '53', '--catalogue-padding', f'--{label}-order', order])

        def launch(cmd, *, stdout, **kwargs):
            self.assertEqual(Path(cmd[3]).name, worker)
            self.assertIn('--overlap-credit', cmd)
            self.assertIn('--catalogue-padding', cmd)
            mode, folder = cmd[4], Path(cmd[6])
            folder.mkdir()

            def save(name, obj):
                (folder / name).write_text(json.dumps(obj))

            save('args.json', dict(output=str(folder), catalogue_padding=True, overlap_credit=True))
            for i, spec in enumerate(self.rounds):
                change = corrupt if i == 0 and mode == label else None
                key = f'{i:04}'
                save(key + '.json', dict(spec, forced_passes=True, captions=True, run_history=True))
                save(key + '.choices.json', [[int(change == 'choices')]])
                save(key + '.pt', dict(moments=int(change == 'checkpoint')))
                save(key + '.audit.json', dict(streamed=True, checked=[dict(deal=0, winner='corp', steps=1)],
                                               replayed=[], disputed=[], native_s=1., recovery_s=0., audit_s=0.))
                arena = dict.fromkeys(TIMERS, 0.)
                arena.update(batches=1, neural_steps=1, readback_bytes=4, upload_bytes=16)
                if early:
                    arena['read_s'] = .5
                    if mode == 'early' and change != 'absent':
                        arena.update(early_frames=1, early_submit_s=(i+1)/8, early_pack_s=(i+1)/16)
                        if change == 'frame_count':
                            arena['early_frames'] = 2
                        elif change == 'overpacked':
                            arena['early_pack_s'] = .2
                        elif change == 'late':
                            arena['early_submit_s'] = .5002
                        elif change == 'nonfinite':
                            arena['early_pack_s'] = float('nan')
                        elif change == 'negative':
                            arena['early_pack_s'] = -.01
                    if mode == 'no-prefill' and i == 0 and corrupt == 'control_key':
                        arena['early_frames'] = 0
                meter = Meter()
                meter.observe((1, 3, 2), arena, 16, 0)
                rows = [dict(arena=arena), dict(actor=meter.result('stock')),
                        dict(iteration=i, teacher_free=True, games=1, decisions=1, corp_wins=1,
                             behavior_sha256='b'*64, rollout_sha256='a'*64)]
                if change == 'repair':
                    # A TS retry has no primary actor record of its own.
                    rows.insert(2, dict(arena=arena.copy()))
                if socket and change != 'absent':
                    size = (1 << 20) if mode == 'socket' else 0
                    rows.insert(0, dict(shadow_transport=mode, round=i, requested=size, effective=2*size))
                if referee or socket or early:
                    fast = (mode == 'referee' or socket or early) and change != 'swap'
                    if early and mode == 'no-prefill' and corrupt == 'slow_control':
                        fast = False
                    rows.insert(0, dict(referee='audit_fast.ts' if fast else 'audit.ts',
                                        script_sha256=('a' if fast else 'b')*64))
                for _ in range(2):
                    if mode == 'menu':
                        rows.append(dict(menu_reads=dict(forward=1, backward=1, board=3, actions=2)))
                    rows.append(dict(ppo_prefill=False))
                    rows.append(dict(ppo=dict(choices=1, loss=int(change == 'metrics'), padding={
                        'board': dict(allocated=3), 'actions': dict(allocated=2), 'steps': dict(allocated=1)})))
                cost = 1. if mode == 'menu' else 2.
                rows.append(dict(epochs_s=[cost, cost], total_s=2*cost+2, peak_MiB=1, save_s=0.,
                                 staging_s=1., rollout_s=1., credit_s=0., early_credit_s=0., reused_credit=True))
                for row in rows:
                    stdout.write((json.dumps(row)+'\n').encode())

        clock = SimpleNamespace(perf_counter=iter([0., 15., 15., 30.]).__next__)
        with (patch.object(self.harness, 'time', clock), redirect_stdout(io.StringIO()),
              patch.object(self.harness.subprocess, 'run', side_effect=launch)):
            self.harness.benchmark(args)
        return json.loads((output / 'comparison.json').read_bytes())

    def test_direction_is_independent_of_order(self):
        for order, modes in menu_plan.MENU_ORDERS.items():
            report = self.trial(order)
            self.assertEqual(tuple(r['mode'] for r in report['runs']), modes)
            self.assertEqual(report['no_prefill_over_menu']['ppo_s'], 2.)
            self.assertEqual(report['no_prefill_over_menu']['staging_ppo_s'], 5 / 3)
            self.assertEqual(report['checkpoints'][0], report['checkpoints'][1])

    def test_offline_verifier_check_binds_the_specific_script_and_all_rounds(self):
        from dual_pair_report import ROUNDS, check_referee
        manifest = {'.neural/actor-a-source/bench/rust/audit_fast.ts': 'a'*64,
                    '.neural/actor-a-source/bench/rust/audit.ts': 'b'*64}
        row = dict(referee_sha256='a'*64, referee_calls=ROUNDS)
        check_referee(row, 'referee', manifest)
        with self.assertRaisesRegex(ValueError, 'pinned TS referee'):
            check_referee(row, 'no-prefill', manifest)
        with self.assertRaisesRegex(ValueError, 'pinned TS referee'):
            check_referee(dict(row, referee_calls=ROUNDS-1), 'referee', manifest)

    def test_referee_runs_compare_both_orders_and_refuse_script_or_action_drift(self):
        old = prefill_plan.scripts()[menu_plan.PREFIX + 'submission_bench.py']
        exec(compile(menu_plan.harness(old, referee=True), self.harness.__file__, 'exec'), vars(self.harness))
        for order, modes in menu_plan.REFEREE_ORDERS.items():
            report = self.trial(order, referee=True)
            self.assertEqual(tuple(r['mode'] for r in report['runs']), modes)
            self.assertEqual(report['no_prefill_over_referee']['ppo_s'], 1.)
            self.assertEqual(report['checkpoints'][0], report['checkpoints'][1])
        for corrupt in ('swap', 'choices', 'checkpoint'):
            with self.subTest(corrupt=corrupt), self.assertRaises(ValueError):
                self.trial('referee-first', corrupt, referee=True)
            self.assertFalse((self.workload.parent / corrupt / 'comparison.json').exists())

    def test_socket_runs_require_fast_verification_and_a_complete_primary_transport(self):
        old = prefill_plan.scripts()[menu_plan.PREFIX + 'submission_bench.py']
        exec(compile(menu_plan.harness(old, socket=True), self.harness.__file__, 'exec'), vars(self.harness))
        for order, modes in menu_plan.SOCKET_ORDERS.items():
            report = self.trial(order, socket=True)
            self.assertEqual(tuple(r['mode'] for r in report['runs']), modes)
            self.assertEqual(report['no_prefill_over_socket']['ppo_s'], 1.)
            for row in report['runs']:
                self.assertEqual(row['socket_stdout'], row['mode'] == 'socket')
                self.assertEqual(row['referee_sha256'], 'a'*64)
        for corrupt in ('absent', 'swap', 'choices', 'checkpoint'):
            with self.subTest(corrupt=corrupt), self.assertRaises(ValueError):
                self.trial('socket-first', corrupt, socket=True)
            self.assertFalse((self.workload.parent / corrupt / 'comparison.json').exists())

    def test_early_submission_covers_every_primary_frame_only_on_treatment(self):
        old = prefill_plan.scripts()[menu_plan.PREFIX + 'submission_bench.py']
        exec(compile(menu_plan.harness(old, early=True), self.harness.__file__, 'exec'), vars(self.harness))
        self.assertEqual(menu_plan.EARLY_ORDERS, {'no-prefill-first': ('no-prefill', 'early'),
                                                  'early-first': ('early', 'no-prefill')})
        for order, modes in menu_plan.EARLY_ORDERS.items():
            report = self.trial(order, early=True)
            self.assertEqual(tuple(r['mode'] for r in report['runs']), modes)
            self.assertEqual(report['no_prefill_over_early']['ppo_s'], 1.)
            for row in report['runs']:
                self.assertEqual(row['referee_sha256'], 'a'*64)
                self.assertEqual(row['referee_calls'], len(self.rounds))
                totals = row['early_frames'], row['early_submit_s'], row['early_pack_s']
                self.assertEqual(totals, (2, 3/8, 3/16) if row['mode'] == 'early' else (0, 0., 0.))
        # A bad first primary must fail even when the second is valid and
        # the combined timings alone would still fall inside the totals.
        for corrupt in ('absent', 'frame_count', 'control_key', 'repair', 'overpacked', 'late', 'nonfinite', 'negative',
                        'swap', 'slow_control', 'choices', 'checkpoint'):
            with self.subTest(corrupt=corrupt), self.assertRaises(ValueError):
                self.trial('early-first', corrupt, early=True)
            self.assertFalse((self.workload.parent / corrupt / 'comparison.json').exists())

    def test_drift_in_any_earlier_update_prevents_paired_result(self):
        for key, reason in [('checkpoint', 'Different checkpoint'), ('choices', 'Different schedules'),
                            ('metrics', 'Changed PPO metrics')]:
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, reason):
                self.trial('menu-first', key)
            self.assertFalse((self.workload.parent / key / 'comparison.json').exists())
