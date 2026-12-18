"""Synthetic terminal receipts, with deliberately opaque checkpoint bytes."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import width_measure as w
from controls import control_checksum
from test_dual_pair_report import write_tar
from test_scorecard import fixtures


REFERENCE = 'c'*64
RIVAL = 'b'*64


def lines(rows):
    return ''.join(json.dumps(row) + '\n' for row in rows).encode()


def archive(width):
    name = f'width-a-scratch-w{width}'
    root = f'.neural/{name}'
    directory = '/job/' + root
    source = '/job/.neural/width-source/bench/neural'
    fixed = dict(training='width-a', training_seed=173, config=dict(width=width, depth=3, mechanics=True),
                 lane='scratch', imitation='a'*64, rival=RIVAL, runtime=dict(version='1.4.4', sha256='d'*64),
                 width_start=dict(recipe='neutral-v1', seed=173), games=1024, batch=1024, evaluation=144,
                 eval_every=32768, workers=16, parallel=1024, groups=1, binary=True, headless=True,
                 deterministic=True, temperature=.6)
    recipe = dict(fixed=fixed, steps=list(w.schedule(32768, 2048, lane='scratch', eval_every=32768)))
    data, hashes, events = {}, {}, []
    for n in range(0, 32769, 2048):
        weights = f'opaque/{width}/{n}'.encode()
        data[f'{root}/scratch-{n:06d}.pt'] = weights
        hashes[n] = sha256(weights).hexdigest()
    saved = data[root + '/experiment.json'] = deepcopy(recipe)
    saved['fixed']['width_start']['sha256'] = hashes[0]
    saved['fixed']['runtime']['executable'] = '/job/bun'

    def panel(n, t):
        stem = f'scratch-{n:06d}-panel-123'
        folder = f'{root}/{stem}'
        weights = f'{directory}/scratch-{n:06d}.pt'
        grid = '--games 144 --deals width-a-development --workers 16 --parallel 1024'
        common = (f'--pool dev --checkpoint {weights} {grid} --baseline hard --runtime bun --groups 1 '
                  '--control-cache .neural/width-a-controls --temperature 0.6 --sample --selective '
                  '--binary --profile --headless --deterministic')
        data[folder + '/plan.json'] = dict(common=common.split(), checkpoint=hashes[n], past=RIVAL,
                                           opponents=list(w.FINAL))
        all_rows = []
        for opponent in w.FINAL:
            rows = list(fixtures(144, (opponent,), cached=True))
            for r in rows:
                r.update(seed=17, checkpoint=hashes[n], reference=REFERENCE, deals='width-a-development',
                         workers=16, parallel=1024, headless=True, binary=True, runtime='bun',
                         deterministic=True, temperature=.6, selective=True)
                if opponent == 'past':
                    r['past'] = RIVAL
                c, b = divmod(r['index'], 12)
                r['outcome'].update(corp=f'c{c}', runner=f'r{b}', lists=[f'{c:016x}', f'{b+24:016x}'],
                                    schedule=[f'dev-corp-{c+1}-a', f'dev-runner-{b+1}-b'])
                if r['corp'] == 'net' and opponent != 'hard':
                    wins = 24 if n == 0 else 48 if width == 192 else 60
                    r['outcome']['winner'] = 'corp' if r['index'] < wins else 'runner'
            controls = [r for r in rows if 'net' not in (r['corp'], r['runner'])]
            digest = control_checksum(rows[0]['control_key'], controls)
            for r in rows:
                r['control_reference'] = digest
            all_rows.extend(rows)
            data[folder + '/' + opponent + '.jsonl'] = lines(rows)
        report = data[folder + '/report.json'] = w.evaluate(all_rows, games=144, details=True)
        data[f'{root}/scratch-{n:06d}-dev.json'] = dict(lane='scratch', end=n, report=stem, seats={
            s: dict(hard=report['seats'][s]['by_opponent']['hard'], transfer=report['seats'][s]['transfer'])
            for s in w.SIDES})
        events.append(dict(time=t, log=f'{directory}/{stem}.log', command=(
            f'python -B -u {source}/panel.py {directory}/{stem} --checkpoint {weights} '
            f'--past /job/.neural/long-d/imitation-049152.pt {grid} --sample --selective --profile '
            '--runtime bun --groups 1 --binary --headless --deterministic --temperature 0.6 '
            '--control-cache .neural/width-a-controls').split()))

    panel(0, 5)
    for i, step in enumerate(recipe['steps']):
        start, end, past = step['start'], step['end'], step['past']
        stem = f'scratch-{end:06d}.123'
        logs = [dict(prior_choices=i*4096, device='RTX 4090', parameters=w.PARAMETERS[width], prints=613),
                dict(teacher_free=True, games=start, used_past_style=False, used_past_ice_style=False,
                     belief_mode='shared', progress_schedule=dict(initial=0., fade=8192, start=0),
                     used_progress=False, used_handicap=False)]
        for j, key in enumerate(w.assignments(fixed, step), 1):
            epoch = dict(ppo=dict(choices=1024, steps=1500, behavior_kl=.002))
            logs.extend([dict(rollout_sha256=key if not i and j == 1 else hashes[end]),
                         dict(iteration=j, scheduled=1024, completed=1024, schedule=key, actor_gae=.8,
                              value_lambda=.95, advantage_rms=.1, learner=dict(corp=1500),
                              ordinary_finishes={}, ordinary_by_pilot={}, practice=0, rollout_seconds=10),
                         epoch, epoch, dict(iteration_seconds=22, ppo_seconds=10, save_seconds=1)])
        logs.append(dict(seconds=48, peak_MiB=1200))
        data[f'{root}/{stem}.log'] = raw = lines(logs)
        record = dict(w.stats(raw.decode().splitlines(), gae=.8), **step, log=stem+'.log',
                      sha256=hashes[end], parent_sha256=hashes[start])
        if past:
            record.update(past_sha256=hashes[past])
        data[f'{root}/scratch-{end:06d}.json'] = record
        command = (f'python -B -u {source}/train.py ppo --output {directory}/{stem}.pt --games 1024 '
                   f"--iterations 2 --pool varied --curriculum {step['curriculum']} --deals width-a "
                   f'--start {start} --seed 173 --matched --profile --beliefs --selective --width {width} '
                   f"--depth 3 --workers 16 --parallel 1024 --batch 1024 --lr {step['lr']} "
                   '--entropy 0.003 --gae 0.8 --value-lambda 0.95 --kl-penalty 0.2 --runtime bun --groups 1 '
                   '--binary --headless --deterministic --bf16 --cuda-graphs --resident --registration-prefix '
                   '--bucket --persistent --ordinary-beliefs --progress 0.0 --progress-start 0 --fade 8192 '
                   f'--teacher-free --checkpoint {directory}/scratch-{start:06d}.pt')
        if not start:
            command += ' --reset-optimizer'
        if past:
            command += f' --opponent league --past {directory}/scratch-{past:06d}.pt'
        events.extend([dict(time=100+50*i, log=f'{directory}/{stem}.log', command=command.split()), record])
    panel(32768, 900)
    data[f'reports/{name}.log'] = lines(events)
    return name, recipe, data


class WidthMeasureTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.attempt = Path(cls.enterClassContext(TemporaryDirectory()))
        cls.base = archive(192)
        cls.wide = archive(256)

    def trial(self, bundle):
        name, recipe, files = bundle
        sha = write_tar(self.attempt / (name + '.tar.gz'), files)
        with patch('torch.load', side_effect=AssertionError('checkpoint deserialization')):
            return w.trial(self.attempt, name, sha, recipe, REFERENCE)

    def test_distinct_initial_weights_identical_openings_and_paired_terminal_scores(self):
        a, b = self.trial(self.base), self.trial(self.wide)
        training = a[0]['training']
        self.assertEqual((training['wall_s'], training['choices'], len(training['rollout_hashes'])),
                         (800, 32768, 32))
        self.assertNotEqual(training['rollout_hashes'][1], b[0]['training']['rollout_hashes'][1])
        comparison = w.compare(a, b)
        json.dumps([a[0], b[0], comparison], allow_nan=False)
        transfer, hard = comparison['rows'][0], comparison['rows'][4]
        self.assertEqual((transfer['initial'], transfer['baseline'], transfer['fork']), (72, 144, 180))
        self.assertAlmostEqual(transfer['pp'], 100/12)
        self.assertEqual((hard['games'], hard['pp']), (144, 0))
        for obj, key in [(b[1], 'field'), (b[1], 'opening'), (b[0]['training']['rollout_hashes'], 0),
                         (b[0]['training']['assignments'], -1)]:
            original, obj[key] = obj[key], 'changed'
            with self.assertRaises(ValueError):
                w.compare(a, b)
            obj[key] = original
        # Same 144 outcomes by winner, different game at one opening. The
        # scorecard still agrees, but these are no longer paired starts.
        name, recipe, files = self.wide
        path = f'.neural/{name}/scratch-000000-panel-123/hard.jsonl'
        records = [json.loads(line) for line in files[path].splitlines()]
        next(r for r in records if r['corp'] == 'net')['outcome']['steps'] += 1
        different = self.trial((name, recipe, {**files, path: lines(records)}))
        with self.assertRaisesRegex(ValueError, 'opening outcomes'):
            w.compare(a, different)

    def test_efficiency_tracks_shared_start_opening_clusters_and_family_dependence(self):
        _, a = self.trial(self.base)
        _, b = self.trial(self.wide)
        # All three rivals flip on the same 12 openings and one Corp
        # family accounts for the full difference at equal games.
        rivals = w.GROUPS['transfer']
        result = w.efficiency(a, b, 'corp', rivals, 3600, 3600)
        self.assertAlmostEqual(result['difference_pp_per_training_hour'], 100/12)
        self.assertAlmostEqual(result['paired95_pp_per_training_hour'][1],
                               100/12 + 100 * 1.95996398454 * (11/(144*143))**.5)
        self.assertEqual(result['omit_family_pp']['corp']['dev-corp-5'], 0)
        self.assertAlmostEqual(result['omit_family_pp']['runner']['dev-runner-4'], 100/12)
        # 36 added wins per rival over two hours vs 24 over one.
        slower = w.efficiency(a, b, 'corp', rivals, 3600, 7200)
        self.assertAlmostEqual(slower['difference_pp_per_training_hour'], -100/24)
        self.assertEqual(slower['omit_family_pp'], result['omit_family_pp'])
        with self.assertRaisesRegex(ValueError, 'clocks'):
            w.efficiency(a, b, 'corp', rivals, 0, 3600)
        b['final'].reverse()
        with self.assertRaisesRegex(ValueError, 'Unmatched openings'):
            w.efficiency(a, b, 'corp', rivals, 3600, 3600)

    def test_checkpoint_chain_and_restart_rejections(self):
        name, recipe, files = deepcopy(self.base)
        root, log = '.neural/' + name, 'reports/' + name + '.log'
        events = [json.loads(line) for line in files[log].splitlines()]
        for change, message in [('reset', 'trainer command'), ('restart', 'launches')]:
            changed = deepcopy(events)
            if change == 'reset':
                changed[1]['command'].remove('--reset-optimizer')
            else:
                del changed[:3]
            with self.assertRaisesRegex(ValueError, message):
                self.trial((name, recipe, {**files, log: lines(changed)}))
        with self.assertRaisesRegex(ValueError, 'initialization'):
            self.trial((name, recipe, {**files, root + '/scratch-000000.pt': b'other'}))
        with self.assertRaisesRegex(ValueError, 'Missing or unexpected Width checkpoint'):
            self.trial((name, recipe, {k: v for k, v in files.items() if not k.endswith('016384.pt')}))
        for key in ('parent_sha256', 'past_sha256'):
            changed = deepcopy(events)
            changed[6][key] = '5'*64
            with self.assertRaisesRegex(ValueError, 'ancestry'):
                self.trial((name, recipe, {**files, log: lines(changed), root+'/scratch-006144.json': changed[6]}))
        first = root + '/scratch-002048.123.log'
        broken = [json.loads(line) for line in files[first].splitlines()]
        del broken[4]
        with self.assertRaisesRegex(ValueError, 'two complete PPO passes'):
            self.trial((name, recipe, {**files, first: lines(broken)}))


if __name__ == '__main__':
    unittest.main()
