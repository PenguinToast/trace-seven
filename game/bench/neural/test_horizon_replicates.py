"""Verify continuous learner schedules and E367's matched Runner critic comparison."""
from copy import deepcopy
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import horizon_replicates as h
import bounded_replicates as bounded
import sample_replicates as native
from controls import control_checksum
from horizon_spec import HORIZON
from scorecard import FINAL
from test_dual_pair_report import write_tar
from test_sample_replicates import panel as native_panel
from test_scorecard import fixtures
from test_structure_replicates import PINS


def lines(records):
    return (''.join(json.dumps(x) + '\n' for x in records)).encode()


def worker_snapshot(path, files, log, mtime):
    """Mirror queue_pack's first member and fractional worker clock."""
    with tarfile.open(path, 'w:gz', compresslevel=1) as tar:
        for name in sorted(files, key=lambda k: k != log):
            data = files[name]
            if not isinstance(data, bytes):
                data = json.dumps(data).encode()
            member = tarfile.TarInfo(name)
            member.size = len(data)
            member.mtime = mtime if name == log else mtime + 300
            tar.addfile(member, io.BytesIO(data))
    return sha256(path.read_bytes()).hexdigest()


class HorizonTest(unittest.TestCase):
    def setUp(self):
        self.temp = Path(self.enterContext(TemporaryDirectory()))
        self.use_seed(self.temp, 'horizon-a')

    def use_seed(self, attempt, seed):
        self.attempt, self.seed = attempt, seed
        self.name = self.seed + '-scratch-base'
        self.prefix = '.neural/' + self.name
        self.where = '/worker/' + self.prefix
        self.path = self.attempt / (self.name + '.tar.gz')
        self.log = 'reports/' + self.name + '.log'
        self.exp = h.recipe(PINS, self.seed)
        self.fixed = self.exp['fixed']
        self.fixed['runtime']['executable'] = '/worker/bun'
        self.data = {self.prefix + '/experiment.json': self.exp}

    def queue(self, name, pair):
        root = self.temp / name
        root.mkdir()
        jobs = []
        for seed, number in pair:
            job = seed + '-scratch-base'
            points = h.boundaries(seed)
            args = (f'scale.py .neural/{job} --imitation initial --rival past --lane scratch '
                    f'--deals {seed} --training-seed {number} --games 1024 --eval-every {points[1]-h.START} '
                    f'--at 245760 --total {points[-1]}').split()
            jobs.append(dict(name=job, args=args))
        (root / 'jobs.json').write_text(json.dumps(dict(jobs=jobs)))
        (root / 'lanes.json').write_text(json.dumps([[j['name']] for j in jobs]))
        return root

    def test_plan_selection_and_lane_binding(self):
        root = self.queue('cloud-horizon-e181', [('horizon-c', 227), ('horizon-d', 229)])
        with patch.object(h, 'plan', return_value=PINS) as check:
            report = h.preflight(root)
            self.assertEqual(tuple(report['assignments']), ('horizon-c', 'horizon-d'))
            self.assertEqual(report['launch'], 'a4f2f67edb09142df74c9bd7de9f0740e7c57f7922c8fbb16f5ce81f84d21b73')
            check.assert_called_once_with(root, pin='06683127f03e38809b0747035b20081a90534b61096338de10e4420240779f3e')
            jobs = root / 'jobs.json'
            original = jobs.read_text()
            for wrong in [original.replace('"227"', '"229"'), original.replace('"horizon-c"', '"horizon-a"')]:
                jobs.write_text(wrong)
                with self.assertRaisesRegex(ValueError, 'Horizon job'):
                    h.preflight(root)
            jobs.write_text(original)
            lanes = root / 'lanes.json'
            lanes.write_text(json.dumps(h.read(lanes)[::-1]))
            for verify in (lambda: h.preflight(root), lambda: h.report(root / 'attempt', root / 'log', partial=True)):
                with self.assertRaisesRegex(ValueError, 'lane order'):
                    verify()
            with self.assertRaisesRegex(ValueError, 'Unknown Horizon'):
                h.preflight(self.temp)

    def test_receipts_require_all_eight_marks_and_exact_digest(self):
        controller = self.attempt / 'controller.log'
        slots = {self.name: 0}
        archive = {self.log: b'worker'}
        for i in range(8):
            archive[self.prefix + f'/scratch-{i}.pt'] = b'opaque' + bytes([i])
        sha = write_tar(self.path, archive)
        prefix = f'dual plan {h.QUEUE} {h.LAUNCH}\nattempt {self.attempt}\ndevice 0 {self.name} 0\n'
        for marks in [8, 2, 0]:
            controller.write_text(prefix + f'{self.name} completed 5 {marks} {sha} 200\n')
            if marks != 8:
                with self.assertRaises(ValueError):
                    h.terminal_receipts(controller, self.attempt, h.QUEUE, h.LAUNCH, slots, training_marks=(8,))
                continue
            self.assertEqual(h.terminal_receipts(controller, self.attempt, h.QUEUE, h.LAUNCH, slots,
                                                 training_marks=(8,)), {self.name: sha})
        with self.assertRaisesRegex(ValueError, 'Unexpected checkpoint'):
            h.snapshot(self.attempt, self.name, sha)
        with self.assertRaisesRegex(ValueError, 'digest'):
            h.snapshot(self.attempt, self.name, 'e'*64, max_checkpoints=8)

    def add_panel(self, n, checkpoint, win):
        stem = f'scratch-{n}-panel-123'
        directory = f'{self.prefix}/{stem}/'
        info = dict(lane='scratch', end=n, report=stem)
        self.data[f'{self.prefix}/scratch-{n}-dev.json'] = info
        all_rows = []
        for opponent in FINAL:
            rows = list(fixtures(144, (opponent,), cached=True))
            for r in rows:
                c, b = divmod(r['index'], 12)
                r.update(seed=17, reference=h.REFERENCE, checkpoint=checkpoint, deals=self.seed+'-development',
                         workers=16, parallel=1024, headless=True, binary=True, selective=True,
                         deterministic=True, runtime='bun', temperature=.6)
                if opponent == 'past':
                    r['past'] = PINS[h.RIVAL]
                r['outcome'].update(lists=[f'{c:016x}', f'{b+24:016x}'], corp=f'c{c}', runner=f'r{b}',
                                    schedule=[f'dev-corp-{c+1}-a', f'dev-runner-{b+1}-b'])
                if r['corp'] == 'net' and opponent != 'hard':
                    r['outcome']['winner'] = 'corp' if r['index'] < win else 'runner'
            key = rows[0]['control_key']
            ref = control_checksum(key, [r for r in rows if 'net' not in (r['corp'], r['runner'])])
            for r in rows:
                r['control_reference'] = ref
            all_rows.extend(rows)
            self.data[directory + opponent + '.jsonl'] = lines(rows)
        self.data[directory + 'report.json'] = h.evaluate(all_rows, games=144, details=True)
        source = '.neural/long-f' if n == h.START else self.where
        return dict(log=f'{self.where}/{stem}.log', command=(
            f'python -B -u /worker/.neural/horizon-source/bench/neural/panel.py {self.where}/{stem} '
            f'--checkpoint {source}/scratch-{n}.pt --past /worker/{h.RIVAL} --games 144 '
            f'--deals {self.seed}-development --workers 16 --parallel 1024 --sample --selective --profile '
            '--runtime bun --groups 1 --binary --headless --deterministic --temperature 0.6 '
            f'--control-cache .neural/{self.seed}-controls').split())

    def add_block(self, step, prior, digests):
        start, n, past = step['start'], step['end'], step['past']
        stem = f'scratch-{n}.123'
        records = [dict(prior_choices=prior, parameters=2610307, prints=613),
                   dict(teacher_free=True, games=start, used_past_style=False, used_past_ice_style=False,
                        belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=h.START),
                        used_progress=False, used_handicap=False)]
        for i, schedule in enumerate(h.assignments(self.fixed, step), 1):
            epoch = dict(ppo=dict(choices=1024, steps=1500, behavior_kl=.002))
            records.extend([dict(iteration=i, scheduled=1024, completed=1024, schedule=schedule,
                                 rollout_sha256=schedule, actor_gae=.8, value_lambda=.95, advantage_rms=.1,
                                 ordinary_finishes={}, ordinary_by_pilot={}, learner=dict(corp=1500),
                                 practice=0, rollout_seconds=10), epoch, epoch,
                            dict(iteration_seconds=22, ppo_seconds=10, save_seconds=1)])
        records.append(dict(seconds=48, peak_MiB=1200))
        payload = lines(records)
        weights = f'opaque {n}'.encode()
        self.data[f'{self.prefix}/scratch-{n}.pt'] = weights
        digests[n] = sha256(weights).hexdigest()
        self.data[f'{self.prefix}/{stem}.log'] = payload
        self.data[f'{self.prefix}/scratch-{n}.json'] = dict(
            h.stats(payload.decode().splitlines(), gae=.8), **step, log=stem + '.log',
            sha256=digests[n], past_sha256=digests[past])
        prev = '.neural/long-f' if start == h.START else self.where
        frozen = '.neural/long-f' if past <= h.START else self.where
        return dict(log=f'{self.where}/{stem}.log', command=(
            f'python -B -u /worker/.neural/horizon-source/bench/neural/train.py ppo --output {self.where}/{stem}.pt '
            f'--games 1024 --iterations 2 --pool varied --curriculum 0.1 --deals {self.seed} --start {start} '
            f"--seed {self.fixed['training_seed']} --matched --profile --beliefs --selective --width 192 --depth 3 --workers 16 "
            f"--parallel 1024 --batch 1024 --lr {step['lr']} --entropy 0.003 --gae 0.8 --value-lambda 0.95 "
            '--kl-penalty 0.2 --runtime bun --groups 1 --binary --headless --deterministic --bf16 --cuda-graphs '
            '--resident --registration-prefix --bucket --persistent --ordinary-beliefs --progress 0.0 '
            f'--progress-start 245760 --fade 253952 --teacher-free --checkpoint {prev}/scratch-{start}.pt '
            f'--opponent league --past {frozen}/scratch-{past}.pt').split())

    def test_terminal_clock_requires_bound_log_and_matching_final_summary(self):
        overview = dict(end=h.END, lane='scratch', report='scratch-262144-panel-123')
        log = lines([overview])
        digest = worker_snapshot(self.path, {self.log: log}, self.log, 1500.25)

        def finish(text=log, launched=1300, receipt=digest):
            return h.terminal_time(self.path, self.name, receipt, text.decode(), overview, launched)

        self.assertEqual(finish(), 1500.25)
        self.assertIsNone(finish(launched=1501))
        self.assertIsNone(finish(log + b'additional output\n'))
        self.assertIsNone(finish(lines([dict(overview, end=h.END - 4096)])))
        with self.assertRaisesRegex(ValueError, 'digest'):
            finish(receipt='a'*64)
        misplaced = write_tar(self.path, {'unexpected.log': log, self.log: log})
        self.assertIsNone(finish(receipt=misplaced))

    def complete_trial(self):
        hashes = {n: PINS[f'.neural/long-f/scratch-{n}.pt'] for n in (243712, 245760)}
        launches = [dict(self.add_panel(h.START, hashes[h.START], 36), time=100)]
        stride = (h.boundaries(self.seed)[1] - h.START) // h.BLOCK
        for i, step in enumerate(self.exp['steps']):
            t = launches[-1]['time'] + (50 if i % stride else 200)
            launches.append(dict(self.add_block(step, 69275274+4096*i, hashes), time=t))
            if step['evaluate']:
                n = step['end']
                launches.append(dict(self.add_panel(n, hashes[n], 36+9*(i+1)), time=t+50))
        self.data[self.log] = lines([*launches, self.data[f'{self.prefix}/scratch-{n}-dev.json']])
        sha = worker_snapshot(self.path, self.data, self.log, 1500.25)
        return sha, launches, hashes

    def test_sixteen_blocks_pair_at_midpoint_without_charging_for_evaluations(self):
        root = self.queue(h.LONG_QUEUE, [('horizon-e', 307), ('horizon-f', 311)])
        with patch.object(h, 'plan', return_value=PINS):
            p = h.preflight(root)
            self.assertEqual(p['panels'], (245760, 262144, 278528))
            self.assertEqual([len(ids) for ids in p['assignments'].values()], [32, 32])
            self.use_seed(root / 'attempt', 'horizon-e')
            self.assertNotIn('eval_every', self.fixed)
            self.attempt.mkdir()
            sha, launches, _ = self.complete_trial()
            controller = root / 'test.log'
            text = (f"dual plan {h.LONG_QUEUE} {p['launch']}\nattempt {self.attempt}\n"
                    f"device 0 {self.name} 0\n{self.name} completed 6 16 {sha} 1600\n")
            controller.write_text(text)
            trial, = h.report(self.attempt, controller, partial=True, halves=True)['trials']
            self.assertEqual(trial['training']['games'], 32768)
            self.assertEqual([p['training_s'] for p in trial['curve']], [0, 400, 800])
            self.assertEqual([p['inclusive_s'] for p in trial['curve']], [200, 800, 1400.25])
            self.assertEqual([r['training_s'] for r in trial['halves']], [400]*8 + [800]*4)
            self.assertEqual(trial['curve'][-1]['adjacent']['start'], 262144)
            controller.write_text(text.replace('completed 6 16', 'completed 6 8'))
            with self.assertRaises(ValueError):
                h.report(self.attempt, controller, partial=True)
            with self.assertRaises(ValueError):
                h.timeline(lines(launches).decode())

    def test_partial_second_lane_only_and_wrong_launch_rejected_in_both_queues(self):
        for name, pair in [(h.QUEUE, [('horizon-a', 163), ('horizon-b', 167)]),
                           ('cloud-horizon-e181', [('horizon-c', 227), ('horizon-d', 229)])]:
            with self.subTest(queue=name), patch.object(h, 'plan', return_value=PINS) as check:
                root = self.queue(name, pair)
                launch, pin, _ = h.QUEUES[name]
                self.use_seed(root / 'attempt-abc', pair[1][0])
                self.attempt.mkdir()
                sha, _, _ = self.complete_trial()
                controller = root / 'operator.log'
                lines = (f'dual plan {name} {launch}\nattempt {self.attempt}\n'
                         f'device 1 {self.name} 0\n{self.name} completed 5 8 {sha} 200\n')
                controller.write_text(lines)
                result = h.report(self.attempt, controller, partial=True)
                check.assert_called_once_with(root, pin=pin)
                self.assertFalse(result['complete'])
                self.assertEqual(result['launch'], launch)
                self.assertEqual([(t['seed'], t['training_seed']) for t in result['trials']], pair[1:])
                with self.assertRaisesRegex(ValueError, 'Missing terminal'):
                    h.report(self.attempt, controller)
                for wrong in [lines.replace(launch, 'f'*64), lines.replace('device 1', 'device 0')]:
                    controller.write_text(wrong)
                    with self.assertRaises(ValueError):
                        h.report(self.attempt, controller, partial=True)

    def test_real_panel_pairing_excludes_each_interleaved_panel_and_detects_wrong_opponent(self):
        sha, launches, hashes = self.complete_trial()
        trial = h.trial(self.attempt, self.seed, sha, PINS)
        self.assertNotIn('halves', trial)
        extended = h.trial(self.attempt, self.seed, sha, PINS, halves=True)
        rows = extended.pop('halves')
        self.assertEqual(extended, trial)
        self.assertEqual(len(rows), 12)
        independent = [r for r in rows if r['seat'] == 'corp' and r['group'] == 'without_past']
        self.assertEqual([(r['games'], r['initial'], r['wins'], r['training_s']) for r in independent],
                         [(288, 72, 144, 200), (288, 144, 216, 200), (288, 72, 216, 400)])
        self.assertEqual([r['pp_per_training_hour'] for r in independent], [450.] * 3)
        self.assertTrue(all(r['pp'] == 0 for r in rows if r['seat'] == 'runner' or r['group'] == 'hard'))
        self.assertEqual(trial['training']['wall_s'], 400)
        self.assertEqual([p['training_s'] for p in trial['curve']], [0, 100, 200, 300, 400])
        self.assertEqual([p['inclusive_s'] for p in trial['curve']], [200, 500, 800, 1100, 1400.25])
        self.assertEqual(trial['training']['with_intermediate_panels_s'], 1000)
        self.assertEqual(trial['training']['inclusive_s'], 1400.25)
        self.assertAlmostEqual(trial['training']['inclusive_games_per_hour'], 16384*3600/1400.25)
        transfer, medium, _, _, hard, runner = trial['curve'][-1]['rows'][:6]
        self.assertEqual((transfer['games'], transfer['wins'], transfer['initial']), (432, 324, 108))
        self.assertEqual((transfer['pp'], hard['pp'], runner['pp']), (50., 0., 0.))
        self.assertEqual(transfer['paired95_pp'], medium['paired95_pp'])
        self.assertIsNone(trial['curve'][0]['adjacent'])
        self.assertEqual(trial['curve'][0]['families'], {})
        for earlier, point in zip(trial['curve'][:-1], trial['curve'][1:], strict=True):
            interval = point['adjacent']
            self.assertEqual((interval['start'], interval['training_s']), (earlier['end'], 100))
            row = interval['rows'][0]
            self.assertEqual(row['initial'], earlier['rows'][0]['wins'])
            self.assertEqual(row['wins'], point['rows'][0]['wins'])
            self.assertAlmostEqual(row['pp'], 12.5)
            self.assertAlmostEqual(row['pp_per_training_hour'], 450.)
            for axis in ('own', 'opposing'):
                families = point['families']['corp']['transfer'][axis]['families']
                self.assertEqual(len(families), 12)
                self.assertEqual(sum(r['before'] for r in families.values()), 108)
                self.assertEqual(sum(r['after'] for r in families.values()), row['wins'])
        # A missing worker mtime cannot be replaced by local archive/receipt times.
        unknown = h.trial(self.attempt, self.seed, worker_snapshot(self.path, self.data, self.log, 0), PINS)
        self.assertIsNone(unknown['training']['inclusive_games_per_hour'])
        self.assertIsNone(unknown['curve'][-1]['inclusive_s'])
        self.assertEqual(unknown['training']['with_intermediate_panels_s'], 1000)
        self.assertEqual(unknown['curve'][-1]['rows'], trial['curve'][-1]['rows'])
        with self.assertRaisesRegex(ValueError, 'launches'):
            h.timeline(lines(launches[:3] + launches[4:]).decode())
        # A newly launched worker truncates the log and skips completed steps.
        with self.assertRaisesRegex(ValueError, 'launches'):
            h.timeline(lines(launches[3:]).decode())
        record = self.data[self.prefix + '/scratch-247808.json']
        key = self.prefix + '/' + record['log']
        payload = self.data[key]
        self.data[key] = payload.replace(b'"completed": 1024', b'"completed": 1023', 1)
        record['incomplete'] = 1
        with self.assertRaisesRegex(ValueError, 'Unmatched log'):
            h.trial(self.attempt, self.seed, write_tar(self.path, self.data), PINS)
        self.data[key] = payload
        record['incomplete'] = 0
        self.data[self.prefix + '/scratch-251904.json']['past_sha256'] = hashes[h.START]
        with self.assertRaisesRegex(ValueError, 'opponent'):
            h.trial(self.attempt, self.seed, write_tar(self.path, self.data), PINS)


class NativeHorizonTests(unittest.TestCase):
    def test_pinned_commands_and_runner_targets(self):
        name, seed = list(HORIZON.seeds.items())[-1]
        queue = dict(args=['.neural/'+name], torch='test', worker='worker')
        hashes = {'scratch.pt': 'parent', 'workload.json': 'work', 'experiment.json': 'plan'}
        epochs = [dict(steps=2000, choices=1600)] * 2
        for arm, horizon, weight in [('control', .95, 1.), ('longer', .98, 1.), ('scaled', .98, .66)]:
            identity, config = bounded.worker(queue, hashes, arm, seed, protocol=HORIZON)
            self.assertEqual(identity['args'][-4:], ['--ppo-no-prefill', '--runner-critic', str(horizon), str(weight)])
            self.assertEqual(config['runner_critic'], [horizon, weight])
            self.assertNotIn('block_sample', config)
            info = dict(value_lambda=horizon, weight=weight, rows=1200, decisions=900,
                        changed=0 if arm == 'control' else 768)
            u = dict(games=432, decisions=1600, behavior_sha256='e'*64, baseline_behavior_sha256='f'*64,
                     runner_critic=info)
            self.assertEqual(bounded.raw_behavior(HORIZON, u, arm, epochs), 'f'*64)
            for changes in [dict(changed=769), dict(rows=1569), dict(decisions=799), dict(weight=True),
                            dict(value_lambda=.97), dict(changed=1 if arm == 'control' else 0)]:
                with self.subTest(arm=arm, changes=changes), self.assertRaises(ValueError):
                    bounded.raw_behavior(HORIZON, dict(u, runner_critic=dict(info, **changes)), arm, epochs)
            for bad in [dict(baseline_behavior_sha256='e'*64), dict(robust_actor={})]:
                with self.assertRaises(ValueError):
                    bounded.raw_behavior(HORIZON, dict(u, **bad), arm, epochs)

    def test_match_opening_and_both_passes_without_matching_later_trajectories(self):
        runs, openings = {}, {}
        for i, arm in enumerate(HORIZON.arms):
            openings[arm] = dict(behavior='a'*64, actions='same', schedule='same', recovery={})
            proof = dict(behavior_sha256=str(i)*64, baseline_behavior_sha256='a'*64, rows=1200,
                         decisions=900, changed=0 if arm == 'control' else 700)
            later = dict(proof, rows=1200+i, baseline_behavior_sha256='b'*64)
            runs[arm] = dict(games=6912, decisions=1600*16,
                             runner_critic=[proof] + [later]*15,
                             coverage=[dict(steps=2000, choices=1600, receipt=None) for _ in range(32)])
        h.critic_coverage(runs, openings)
        self.assertEqual(runs['scaled']['runner_targets']['changed'], 11200)
        self.assertEqual(runs['control']['ppo_work']['choices'], 51200)
        for mutate in [
                lambda r, o: o['control'].update(behavior='different'),
                lambda r, o: o['longer'].update(recovery={'disputed': 'different'}),
                lambda r, o: r['scaled']['runner_critic'][0].update(changed=699),
                lambda r, o: r['scaled']['runner_critic'][0].update(behavior_sha256='1'*64),
                lambda r, o: r['longer']['runner_critic'][0].update(decisions=901),
                lambda r, o: r['scaled']['coverage'][1].update(steps=1999),
                lambda r, o: r['control']['coverage'][-1].update(receipt={}),
                lambda r, o: r['longer']['coverage'].pop()]:
            trial, first = deepcopy((runs, openings))
            mutate(trial, first)
            with self.assertRaises(ValueError):
                h.critic_coverage(trial, first)

    def test_reversed_order_keeps_both_critic_contrasts_and_separate_hard_panel(self):
        order = ['scaled', 'longer', 'control']
        runs = {arm: dict(games=6912, wall_s=1800) for arm in order}
        panels = {k: native_panel('base') for k in ['direct', 'full', *order, *(a+'-mid' for a in order)]}
        panels['scaled'] = native_panel('priority')  # One extra Runner win against each transfer rival.
        pairs = [('full', 'direct'), *((a, b) for b in order for a in ('full', 'direct')),
                 ('control', 'longer'), ('control', 'scaled'), ('longer', 'scaled')]
        recorded = [dict(before=a, treatment=b, rows=list(native.heads.compare(panels[a], panels[b])))
                    for a, b in pairs]
        def read_rows():
            return {(r['at_games'], r['seat'], r['opponent']): r for r in
                    native.results(panels, runs, order, recorded, protocol=HORIZON)}

        rows = read_rows()
        self.assertEqual(len(rows), 24)
        end = rows[6912, 'runner', 'transfer']
        self.assertAlmostEqual(end['differences']['longer-scaled']['pp'], 100/144)
        self.assertIsNotNone(end['differences']['control-scaled']['paired95_pp'])
        self.assertAlmostEqual(end['since_direct']['scaled']['pp_per_training_hour'], 200/144)
        self.assertEqual(rows[6912, 'runner', 'hard']['differences']['control-scaled']['pp'], 0)
        self.assertNotIn('pp_per_training_hour', rows[3456, 'runner', 'transfer']['since_direct']['scaled'])
        panels['longer-mid'][1][0].winners['hard', 'hard'] = 'runner'
        with self.assertRaises(ValueError):
            read_rows()


if __name__ == '__main__':
    unittest.main()
