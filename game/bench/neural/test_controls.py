"""Check scripted and frozen control reuse without a simulator or a GPU."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache, reference_hash
from scorecard import evaluate


PAST = 'c' * 64
INFERENCE = dict(precision='high', device='cpu', temperature=1.)


def schedule(opponent='guarded', start=2):
    jobs = []
    for index in range(start, start + 2):
        jobs.append(dict(index=index, corp='hard', runner=opponent))
        jobs.append(dict(index=index, corp='net', runner=opponent))
        if opponent != 'hard':
            jobs.append(dict(index=index, corp=opponent, runner='hard'))
        jobs.append(dict(index=index, corp=opponent, runner='net'))
    return jobs


def play(jobs, pool='dev'):
    return [dict(i=i, winner='runner', reason='points', steps=79,
                 corp='corp_id', runner='runner_id', lists=[f'{j["index"]:016x}', 'a'*16],
                 schedule=[f'{pool}-corp-{j["index"]}-a', f'{pool}-runner-1-b'])
            for i, j in enumerate(jobs)]


class ControlTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name) / 'cache'
        self.config = dict(pool='dev', maxSteps=300, manual=False, workers=2, parallel=4, runtime=sys.executable)

    def cache(self, jobs=None, reference='a'*64, seed=17, sample=True, deals='fixed',
              past=None, inference=None, path_bound=False, **changes):
        config = dict(self.config, seed=deals, **changes)
        return ControlCache(self.folder, config, jobs if jobs is not None else schedule(),
                            reference, seed, sample, past=past, inference=inference, path_bound=path_bound)

    def test_rule_dependencies_outside_engine_invalidate_both_control_kinds(self):
        root = self.folder.parent / 'game'
        with patch('controls.__file__', str(root / 'bench/neural/controls.py')):
            for name in ('heist/physical.ts', 'puzzles/turnHistory.ts', 'story/chapters/01.ts'):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b'initial\r\n')
                before = reference_hash()
                path.write_bytes(b'initial\n')
                self.assertEqual(reference_hash(), before)
                path.write_bytes(b'changed\n')
                after = reference_hash()
                for rival in ('guarded', 'past'):
                    kwargs = dict(past=PAST, inference=INFERENCE) if rival == 'past' else {}
                    jobs = schedule(rival)
                    first = self.cache(jobs, reference=before, **kwargs)
                    first.run(play)
                    first.commit()
                    calls = []
                    second = self.cache(jobs, reference=after, **kwargs)
                    second.run(lambda batch: calls.append(batch) or play(batch))
                    self.assertEqual(calls, [[j for j in jobs if 'net' not in j.values()],
                                             [j for j in jobs if 'net' in j.values()]])

    def test_both_seats_reassembled_with_identical_live_batch_on_hits(self):
        for pool in ('dev', 'confirm'):
            for opponent in ('guarded', 'medium', 'hard', 'past'):
                with self.subTest(pool=pool, opponent=opponent):
                    self.check_reuse(pool, opponent)

    def test_compact_and_full_challengers_share_only_isolated_full_controls(self):
        for rival in ('hard', 'past'):
            jobs = schedule(rival)
            kwargs = dict(manual=True, version=2, binary=True)
            if rival == 'past':
                kwargs.update(past=PAST, inference=INFERENCE)
            live = [j for j in jobs if 'net' in j.values()]
            baseline = [j for j in jobs if 'net' not in j.values()]
            first = self.cache(jobs, profiles={'net': 'manual-compact-2'}, **kwargs)
            cold = []
            first.run(lambda batch: cold.append(batch) or play(batch))
            first.commit()
            self.assertEqual(cold, [baseline, live])
            for flags in ({}, {'profiles': {'net': 'manual-compact-3-pass'}},
                          {'profiles': {'net': 'manual-compact-10-pass'}},
                          {'profiles': {'net': 'manual-compact-11-pass'}}):
                other = self.cache(jobs, **kwargs, **flags)
                calls = []
                rows = other.run(lambda batch: calls.append(batch) or play(batch))
                self.assertEqual(rows, play(jobs))
                self.assertEqual((first.key, first.checksum), (other.key, other.checksum))
                self.assertEqual(calls, [live])
                self.assertEqual(other.hits, len(baseline))
            self.assertNotEqual(first.key, self.cache(jobs, **dict(kwargs, binary=False)).key)

    def test_refuse_to_ignore_any_non_challenger_profile_or_unsafe_compact_configuration(self):
        config = dict(self.config, profiles={'net': 'manual-compact-2'}, manual=True, version=2)
        for update in (dict(profiles={}), dict(profiles={'past': 'manual-compact-3'}),
                       dict(profiles={'net': 'manual-compact-10'}), dict(profiles={'net': 'manual-compact-11'}),
                       dict(profiles={'net': 'manual-compact-2', 'past': 'manual-compact-2'}),
                       dict(pool='confirm'), dict(registrationPrefix=True), dict(selective=True)):
            with self.subTest(update=update), self.assertRaisesRegex(ValueError, 'compact|Compact'):
                self.cache(**dict(config, **update))
        with self.assertRaisesRegex(ValueError, 'control cache'):
            ControlCache(None, config, schedule(), 'b'*64, 7, True)

    def check_reuse(self, pool, opponent):
        jobs = schedule(opponent)
        controls = [j for j in jobs if 'net' not in j.values()]
        live = [j for j in jobs if 'net' in j.values()]
        settings = dict(pool=pool, deals=pool + '-' + '1'*32)
        if opponent == 'past':
            settings.update(past=PAST, inference=INFERENCE)
        calls = []

        def run(group):
            calls.append(group)
            return play(group, pool)

        cold = self.cache(jobs, **settings)
        initial = cold.run(run)
        self.assertEqual(initial, play(jobs, pool))
        self.assertEqual(cold.path.parent, self.folder / pool)
        self.assertFalse(cold.path.exists())
        cold.commit()
        self.assertEqual(cold.hits, 0)
        self.assertEqual(calls, [controls, live])

        def changed_challenger(group):
            # Never replay a frozen control in a different inference batch.
            self.assertEqual(group, live)
            return [dict(row, winner='corp', steps=115) for row in run(group)]

        warm = self.cache(jobs, temperature=.6, **settings)
        self.assertEqual(cold.path, warm.path)
        result = warm.run(changed_challenger)
        warm.commit()
        self.assertEqual(calls, [controls, live, live])
        self.assertEqual(warm.hits, 2 if opponent == 'hard' else 4)
        self.assertEqual((cold.key, cold.checksum), (warm.key, warm.checksum))
        for job, row, before in zip(jobs, result, initial, strict=True):
            self.assertEqual(row, dict(before, winner='corp', steps=115) if job in live else before)
        self.assertEqual(json.dumps(self.cache(jobs, **settings).run(run)), json.dumps(initial))

    def test_exported_games_bind_controls_to_deals_and_pilots(self):
        jobs = schedule('past')
        cache = self.cache(jobs, past=PAST, inference=INFERENCE)
        results = cache.run(play)
        rows = [dict(job, seed=17, pool='dev', deals='fixed', sample=True, manual=False, version=2,
                     search=0, split_controls=True, checkpoint='f'*64, reference='a'*64, past=PAST,
                     control_key=cache.key, control_reference=cache.checksum, outcome=outcome)
                for job, outcome in zip(jobs, results, strict=True)]
        self.assertEqual(evaluate(rows, start=2)['settings']['controls']['past'], cache.checksum)
        # A different challenger result may use the same frozen controls.
        rows[1]['outcome']['winner'] = 'corp'
        self.assertEqual(evaluate(rows, start=2)['seats']['corp']['by_opponent']['past']['wins'], 1)
        # Even identical winners cannot make the two control seats interchangeable.
        rows[0]['outcome'], rows[2]['outcome'] = rows[2]['outcome'], rows[0]['outcome']
        with self.assertRaisesRegex(ValueError, 'Control results'):
            evaluate(rows, start=2)

    def test_disabled_cache_still_isolates_past_from_challengers(self):
        for opponent in ('past', 'guarded'):
            jobs = schedule(opponent)
            cache = ControlCache(None, {}, jobs, '', 17, True)
            for _ in range(2):
                calls = []
                result = cache.run(lambda group: calls.append(group) or play(group))
                cache.commit()
                self.assertEqual(result, play(jobs))
                self.assertEqual(calls, [jobs[::2], jobs[1::2]] if opponent == 'past' else [jobs])
                self.assertEqual(cache.hits, 0)
                self.assertIsNone(cache.key)
        self.assertFalse(self.folder.exists())

    def test_rejects_custom_decks_incomplete_matches_and_mixed_opponents(self):
        for settings in (dict(pool='swiss'), dict(decks=[]), dict(pool='confirm', decks=[])):
            with self.assertRaises(ValueError):
                self.cache(**settings)
        jobs = schedule()
        for bad in (jobs[1:], jobs[:-1], jobs + jobs[:1], jobs[:4] + schedule('medium')[4:],
                    [*jobs[:1], dict(jobs[1], runner='medium'), *jobs[2:]]):
            with self.subTest(jobs=bad), self.assertRaises(ValueError):
                self.cache(bad).run(play)
        with self.assertRaises(ValueError):
            self.cache(pool='confirm').run(play)

    def test_relocated_identical_bun_reuses_scripted_and_frozen_controls(self):
        old = dict(executable='/first/bun', version='1.4.4', sha256='a'*64)
        moved = dict(old, executable='/second/bun')
        for rival in ('hard', 'guarded', 'medium', 'past'):
            extra = dict(past=PAST, inference=INFERENCE) if rival == 'past' else {}
            def key():
                return self.cache(schedule(rival), runtime='bun', **extra)
            with patch('controls.runtime_identity', return_value=old):
                baseline = key()
                fixed = self.cache(schedule(rival), runtime='bun', path_bound=True, **extra)
                self.assertNotEqual(fixed.key, baseline.key)
                baseline.run(play)
                baseline.commit()
            with patch('controls.runtime_identity', return_value=moved):
                fresh = key()
                shifted = self.cache(schedule(rival), runtime='bun', path_bound=True, **extra)
                self.assertNotEqual(shifted.key, fixed.key)
                calls = []
                fresh.run(lambda jobs: calls.append(jobs) or play(jobs))
                self.assertEqual(fresh.key, baseline.key)
                self.assertEqual(fresh.hits, len(fresh.controls))
                self.assertEqual(len(calls), 1)
                self.assertTrue(all('net' in j.values() for j in calls[0]))
            with patch('controls.runtime_identity', return_value=old):
                with self.assertRaises((RuntimeError, ValueError)):
                    fresh.commit()
            for changed in (dict(moved, version='2'), dict(moved, sha256='b'*64)):
                with patch('controls.runtime_identity', return_value=changed):
                    self.assertNotEqual(key().key, baseline.key)

    def test_past_requires_frozen_checkpoint_and_inference_identity(self):
        for past, inference in ((None, INFERENCE), ('bad', INFERENCE), (PAST, None), (PAST, {})):
            with self.assertRaises(ValueError):
                self.cache(schedule('past'), past=past, inference=inference)
        with self.assertRaises(ValueError):
            self.cache(schedule('hard'), past=PAST)

    def test_frozen_drift_and_fresh_confirmation_deals_require_new_controls(self):
        def frozen(past=PAST, inference=INFERENCE, deals='confirm-' + '1'*32, **changes):
            return self.cache(schedule('past'), past=past, inference=inference, pool='confirm',
                              deals=deals, **changes)

        original = frozen()
        original.run(lambda group: play(group, 'confirm'))
        original.commit()
        for other in (frozen(past='d'*64), frozen(inference=dict(INFERENCE, precision='highest')),
                      frozen(inference=dict(INFERENCE, device='cuda:0')),
                      frozen(inference=dict(INFERENCE, temperature=.6)), frozen(workers=1),
                      frozen(parallel=2), frozen(deals='confirm-' + '2'*32)):
            self.assertNotEqual(original.path, other.path)
            calls = []
            other.run(lambda group: calls.append(group) or play(group, 'confirm'))
            self.assertEqual(calls, [schedule('past')[::2], schedule('past')[1::2]])
            self.assertEqual(other.hits, 0)

    def test_concurrent_publish_never_replaces_the_first_frozen_reference(self):
        jobs = schedule('past')
        first, same, different = [self.cache(jobs, past=PAST, inference=INFERENCE) for _ in range(3)]
        first.run(play)
        same.run(play)
        different.run(lambda group: [dict(row, steps=80) for row in play(group)])
        first.commit()
        same.commit()
        with self.assertRaises(RuntimeError):
            different.commit()
        warm = self.cache(jobs, past=PAST, inference=INFERENCE)
        self.assertEqual(warm.run(play), play(jobs))
        self.assertEqual(warm.hits, 4)

    def test_copied_or_corrupted_entries_rejected(self):
        original = self.cache()
        original.run(play)
        original.commit()
        data = original.path.read_bytes()
        for other in (self.cache(seed=18), self.cache(sample=False), self.cache(reference='b'*64),
                      self.cache(deals='fresh'), self.cache(manual=True), self.cache(maxSteps=350),
                      self.cache(pool='confirm'), self.cache(workers=1),
                      self.cache(schedule('medium')), self.cache(schedule(start=3))):
            self.assertNotEqual(original.path, other.path)
            other.path.parent.mkdir(parents=True, exist_ok=True)
            other.path.write_bytes(data)
            with self.assertRaisesRegex(ValueError, 'corrupt'):
                other.run(play)
        changed = json.loads(data)
        changed['controls'][0]['winner'] = 'corp'
        original.path.write_text(json.dumps(changed), encoding='utf8')
        with self.assertRaisesRegex(ValueError, 'corrupt'):
            original.run(play)

    def test_changes_to_runtime_prevent_publication_and_reuse(self):
        cache = self.cache()
        cache.run(play)
        for field in ('version', 'sha256', 'executable'):
            with patch('controls.runtime_identity', return_value={**cache.runtime, field: 'different'}):
                self.assertNotEqual(cache.path, self.cache().path)
                with self.assertRaisesRegex(RuntimeError, 'runtime changed'):
                    cache.commit()
        self.assertFalse(self.folder.exists())
        cache.commit()
        warm = self.cache()
        warm.run(play)
        with patch('controls.runtime_identity', return_value={**cache.runtime, 'sha256': 'different'}):
            with self.assertRaisesRegex(RuntimeError, 'runtime changed'):
                warm.commit()

    def test_stalls_malformed_groups_and_mismatched_live_decks(self):
        cache = self.cache()
        for bad in (lambda jobs: play(jobs)[1:], lambda jobs: play(jobs)[::-1],
                    lambda jobs: [dict(row, winner=None) for row in play(jobs)],
                    lambda jobs: [dict(row, planning={}) for row in play(jobs)]):
            with self.assertRaises(ValueError):
                cache.run(bad)
            cache.commit()
        # Preserve an unfinished challenger for the evaluator to report.
        rows = cache.run(lambda jobs: [dict(row, winner=None) if 'net' in j.values() else row
                                      for row, j in zip(play(jobs), jobs)])
        self.assertIsNone(rows[1]['winner'])
        cache.commit()
        self.assertFalse(self.folder.exists())
        cache.run(play)
        cache.commit()
        for change in (dict(lists=['0'*16, 'a'*16]), dict(corp='different'),
                       dict(schedule=['dev-corp-1-a', 'dev-runner-1-b'])):
            with self.assertRaisesRegex(ValueError, 'Unmatched'):
                self.cache().run(lambda jobs: [dict(row, **change) for row in play(jobs)])


if __name__ == '__main__':
    unittest.main()
