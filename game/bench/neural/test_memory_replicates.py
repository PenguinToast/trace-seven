"""Local, synthetic E128 paired receipts and trainer logs."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import memory_replicates as reader
from curve import difference
from latent_replicates import GROUPS
import test_context_replicates as fixtures
from test_dual_pair_report import write_tar
from test_structure_replicates import PINS


class MemoryTest(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory()))
        self.attempt = root / reader.QUEUE / 'attempt-local'
        self.attempt.mkdir(parents=True)
        self.log = root / 'controller.log'

    def test_terminal_prefix_is_independent_for_each_device(self):
        head = f'dual plan {reader.QUEUE} {reader.STUDY.launch}\nattempt {self.attempt}\n'
        entries = [f"memory-a-{job} completed 1 {0 if 'pair' in job else 2} {'a'*64} 3\n"
                   for job in reader.STUDY.jobs]
        body = entries[0] + entries[0].replace('memory-a', 'memory-b') + ''.join(entries[1:3])
        self.log.write_text(head + body + 'attempt other\n' + entries[3])
        hashes, missing = reader.receipts(self.log, self.attempt, True)
        self.assertEqual((len(hashes), len(missing)), (4, 8))
        self.assertNotIn('memory-a-scratch-connected', hashes)
        with self.assertRaisesRegex(ValueError, 'Missing terminal'):
            reader.receipts(self.log, self.attempt, False)
        for bad in (head + body + entries[4], head + entries[1] + entries[0], head + body + entries[0],
                    head + 'device 1 memory-a-scratch-base 1\n' + body, head.replace(reader.STUDY.launch, 'bad') + body):
            self.log.write_text(bad)
            with self.assertRaises(ValueError):
                reader.receipts(self.log, self.attempt, True)

    def test_partial_never_implies_a_comparison_from_finished_arms_alone(self):
        self.log.write_text(f'dual plan {reader.QUEUE} {reader.STUDY.launch}\nattempt {self.attempt}\n'
                            + ''.join(f"memory-a-{job} completed 1 2 {'a'*64} 3\n" for job in reader.STUDY.jobs[:2]))
        games = fixtures.OutcomesTest.games(72)
        panel = ('rows', 'field', games)
        timing = dict(rollout_hashes=['a'*64], assignments=['same'], wall_s=1800)
        base = (timing, (panel, panel))

        def partial(other):
            with patch.object(reader, 'plan', return_value=PINS), \
                    patch.object(reader, 'arm_data', side_effect=[base, (other, (panel, panel))]):
                return reader.report(self.attempt, self.log, partial=True)

        data = partial(timing)
        self.assertFalse(data['complete'])
        self.assertNotIn('contrasts', data)
        self.assertEqual(data['trials'][0]['pairs'], {})
        with self.assertRaisesRegex(ValueError, 'rollout'):
            partial(dict(timing, rollout_hashes=['b'*64]))

    def test_mode_resume_and_actual_suffix_exposures_across_two_passes(self):
        name = 'memory-a-scratch-detached'
        exp = reader.recipe(reader.STUDY, PINS, 'memory-a', 'detached')
        exp['fixed']['runtime']['executable'] = '/tmp/bun'
        root = '.neural/' + name
        out = '/work/' + root
        files = {root + '/experiment.json': exp,
                 root + '/scratch-245760-dev.json': dict(initial_from='.neural/memory-a-scratch-base')}
        launches = []
        for i, step in enumerate(exp['steps']):
            start, end = step['start'], step['end']
            log = f'scratch-{end}.123.log'
            parent = out if i else '.neural/long-f'
            command = (f'python -B -u /work/.neural/memory-source/bench/neural/train.py ppo '
                       f'--output {out}/scratch-{end}.123.pt --games 1024 --iterations 2 --pool varied '
                       f'--curriculum 0.1 --deals memory-a --start {start} --seed 127 --matched --profile '
                       '--beliefs --selective --width 192 --depth 3 --workers 16 --parallel 1024 --batch 1024 '
                       f"--lr {step['lr']} --entropy 0.003 --gae 0.8 --value-lambda 0.95 --kl-penalty 0.2 "
                       '--runtime bun --groups 1 --binary --headless --deterministic --bf16 --cuda-graphs '
                       '--resident --registration-prefix --bucket --persistent --ordinary-beliefs '
                       '--memory-credit detached --length 32 --progress 0.0 --progress-start 245760 --fade 253952 '
                       f'--teacher-free --checkpoint {parent}/scratch-{start}.pt --opponent league '
                       f"--past .neural/long-f/scratch-{step['past']}.pt")
            launches.append(dict(time=100+i*90, command=command.split(), log=out + '/' + log))
            records = [dict(parameters=2610307, prints=613, prior_choices=69275274 + i*4*4000),
                       dict(teacher_free=True, games=start, used_past_style=False, used_past_ice_style=False,
                            belief_mode='shared', progress_schedule=dict(initial=0., fade=253952, start=245760),
                            used_progress=False, used_handicap=False, memory_credit='detached')]
            for n, assignment in enumerate(reader.assignments(exp['fixed'], step), 1):
                records += [dict(ordinary_finishes={'corp/points': 1024}, ordinary_by_pilot={}, iteration=n,
                                 schedule=assignment, rollout_sha256=assignment, learner=dict(corp=5000, runner=4000),
                                 memory_suffix=dict(corp=dict(steps=2000, choices=700),
                                                    runner=dict(steps=1500, choices=800)),
                                 actor_gae=.8, value_lambda=.95, advantage_rms={}, scheduled=1024, completed=1024,
                                 practice=0, rollout_seconds=15),
                            *[dict(ppo=dict(steps=9000, choices=4000, behavior_kl=.01))]*2,
                            dict(iteration_seconds=33, ppo_seconds=17, save_seconds=1)]
            lines = [json.dumps(row) for row in records + [dict(seconds=68, peak_MiB=1200)]]
            files[root + '/' + log] = '\n'.join(lines).encode()
            binary = str(end).encode()
            files[f'{root}/scratch-{end}.pt'] = binary
            files[f'{root}/scratch-{end}.json'] = dict(reader.stats(lines, gae=.8, memory_credit='detached'),
                                                      **step, sha256=sha256(binary).hexdigest(), log=log,
                                                      past_sha256=PINS[f".neural/long-f/scratch-{step['past']}.pt"])
        launches.append(dict(time=280, command=['python', '-B', '-u', 'panel.py']))

        def check():
            files[f'reports/{name}.log'] = '\n'.join(map(json.dumps, launches)).encode()
            sha = write_tar(self.attempt / f'{name}.tar.gz', files)
            with patch.object(reader, 'verified_panels'):
                return reader.arm_data(self.attempt, PINS, {name: sha}, 'memory-a', 'detached')[0]

        timing = check()
        self.assertEqual((timing['choices'], timing['wall_s'], timing['trainer_s']), (16000, 180, 136))
        self.assertEqual(timing['budgets'][1]['seats']['runner'], dict(steps=8000, suffix=3000, suffix_choices=1600))
        second = launches[1]['command']
        for correct, wrong in [('32', '16'), ('detached', 'connected'), (out+'/scratch-247808.pt', 'base.pt')]:
            launches[1]['command'] = [wrong if x == correct else x for x in second]
            with self.assertRaisesRegex(ValueError, 'command'):
                check()
        launches[1]['command'] = second
        log = root + '/scratch-249856.123.log'
        files[log] = files[log].replace(b'"choices": 800', b'"choices": 1501')
        with self.assertRaisesRegex(ValueError, 'suffix counts'):
            check()

    def test_paired_worker_has_to_match_exact_treatment_budgets_and_scores(self):
        games = {arm: fixtures.OutcomesTest.games(n) for arm, n in
                 [('initial', 36), ('base', 72), ('detached', 72), ('connected', 108)]}
        first = '8'*64
        timing = {arm: dict(rollout_hashes=[first], budgets=[dict(choices=n)]) for n, arm in
                  enumerate(('base', 'detached', 'connected'), 1)}
        for left in ('base', 'detached'):
            rows = []
            for seat in ('corp', 'runner'):
                for group, rivals in GROUPS.items():
                    a, b, c = (36, 72, 108) if seat == 'corp' else (144, 144, 144)
                    n = len(rivals)
                    rows.append(dict(end=249856, seat=seat, group=group, games=144*n, initial=a*n, baseline=b*n,
                                     fork=c*n, baseline_rate=b/144, fork_rate=c/144,
                                     **difference(games['connected'], games[left], seat, rivals)))
            blocks = dict(baseline=timing[left]['budgets'], fork=timing['connected']['budgets'])
            evidence = dict(treatment='memory_credit', before=None if left == 'base' else left, after='connected',
                            training_blocks=blocks, initial_rollout=first, rows=rows)

            def verify(**changes):
                saved = dict(start=245760, deals=144, lanes=dict(scratch=dict(evidence, **changes)))
                return reader.contrast(saved, 'memory-a', PINS[reader.PARENT], left, 'connected', timing, games)

            score = verify()['rows']
            self.assertEqual((len(score), score[0]['pp'], score[0]['games']), (10, 25., 432))
            bad = deepcopy(rows)
            bad[-1]['fork'] -= 1
            for wrong in (dict(rows=bad), dict(before='connected'), dict(initial_rollout='9'*64),
                          dict(training_blocks=dict(blocks, baseline=blocks['fork']))):
                with self.assertRaises(ValueError):
                    verify(**wrong)


if __name__ == '__main__':
    unittest.main()
