"""Check development control reuse without a simulator or a GPU."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from controls import ControlCache


def schedule(opponent='guarded', start=2):
    jobs = []
    for index in range(start, start + 2):
        jobs.append(dict(index=index, corp='hard', runner=opponent))
        jobs.append(dict(index=index, corp='net', runner=opponent))
        if opponent != 'hard':
            jobs.append(dict(index=index, corp=opponent, runner='hard'))
        jobs.append(dict(index=index, corp=opponent, runner='net'))
    return jobs


def play(jobs):
    return [dict(i=i, winner='runner', reason='points', steps=79,
                 corp='corp_id', runner='runner_id', lists=[f'{j["index"]:016x}', 'a'*16],
                 schedule=[f'dev-corp-{j["index"]}-a', 'dev-runner-1-b'])
            for i, j in enumerate(jobs)]


class ControlTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name) / 'cache'
        self.config = dict(pool='dev', maxSteps=300, manual=False, seed='fixed', runtime=sys.executable)

    def cache(self, jobs=None, reference='a'*64, seed=17, sample=True, deals='fixed', **changes):
        config = dict(self.config, seed=deals, **changes)
        return ControlCache(self.folder, config, jobs or schedule(), reference, seed, sample)

    def test_both_seats_reassembled_with_identical_live_batch_on_hits(self):
        for opponent in ('guarded', 'hard'):
            jobs = schedule(opponent)
            calls = []

            def run(group):
                calls.append(group)
                return play(group)

            cold = self.cache(jobs)
            initial = cold.run(run)
            self.assertEqual(initial, play(jobs))
            self.assertFalse(cold.path.exists())
            cold.commit()
            self.assertEqual(cold.hits, 0)
            warm = self.cache(jobs)
            result = warm.run(lambda group: [dict(row, winner='corp') for row in run(group)])
            self.assertEqual(len(calls), 3)
            self.assertEqual(calls[1], calls[2])
            self.assertEqual(warm.hits, 2 if opponent == 'hard' else 4)
            self.assertEqual([r['i'] for r in result], list(range(len(jobs))))
            for job, row in zip(jobs, result):
                self.assertEqual(row['winner'], 'corp' if 'net' in job.values() else 'runner')
            self.assertEqual(json.dumps(self.cache(jobs).run(play)), json.dumps(initial))

    def test_past_and_disabled_runs_are_always_live(self):
        for cache in (self.cache(schedule('past')), ControlCache(None, {}, schedule('past'), '', 17, True),
                      ControlCache(None, {}, schedule(), '', 17, True)):
            for _ in range(2):
                calls = []
                result = cache.run(lambda group: calls.append(group) or play(group))
                cache.commit()
                self.assertEqual(result, play(cache.jobs))
                past = cache.jobs == schedule('past')
                self.assertEqual(calls, [cache.jobs[::2], cache.jobs[1::2]] if past else [cache.jobs])
                self.assertEqual(cache.hits, 0)
        self.assertFalse(self.folder.exists())
        for settings in (dict(pool='confirm'), dict(pool='swiss'), dict(decks=[])):
            with self.assertRaisesRegex(ValueError, 'development field'):
                self.cache(**settings)

    def test_copied_or_corrupted_entries_rejected(self):
        original = self.cache()
        original.run(play)
        original.commit()
        data = original.path.read_bytes()
        for other in (self.cache(seed=18), self.cache(sample=False), self.cache(reference='b'*64),
                      self.cache(deals='fresh'), self.cache(manual=True), self.cache(maxSteps=350),
                      self.cache(schedule('medium')), self.cache(schedule(start=3))):
            self.assertNotEqual(original.path, other.path)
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
