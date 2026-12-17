import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from breaker_audit import report, summarize
from run_audit import OPPONENTS, candidate_index, jobs


def run(server='remote1', turn=3, breaker=False, **changes):
    before = dict(turn=turn, server=server, clicks=3, credits=5, corpCredits=3, grip=3, tags=0,
                  ice=1, rezzed=[dict(id='ice')], roots=1, advancement=2,
                  programs=[dict(id='cats_cradle' if breaker else 'fermenter')])
    before.update(changes)
    return dict(server=server, turn=turn, before=before, accesses=1, steals=0)


def game(runs, winner='runner'):
    return dict(deal='d/0', audit=dict(runs=runs), outcome=dict(winner=winner))


class BreakerAuditTest(unittest.TestCase):
    programs = dict(cats_cradle=True, fermenter=False)

    def test_game_denominator_and_run_events_are_separate(self):
        rows = [game([]), game([dict(run(breaker=True), accesses=3, steals=2), run(breaker=True)]),
                game([dict(run(), before=None)]), game([run()], None)]
        stats = summarize(rows, self.programs)
        self.assertEqual(stats['gameBreakerRate'], .25)
        self.assertEqual([stats[k] for k in ('noRunGames', 'gamesMissingSnapshots', 'capped')], [1, 1, 1])
        self.assertEqual(stats['all']['runs'], 3)
        g = stats['advancedRemoteRezzed']
        self.assertEqual((g['withBreaker'], g['accessed'], g['accesses'], g['stole'], g['steals']), (2, 2, 4, 1, 2))
        self.assertIsNone(stats['noBreaker']['accessRate'])

    def test_same_turn_revisits_need_an_actual_access_and_matching_destination(self):
        rs = [dict(run(), accesses=0), run(), run('remote2'), run(clicks=1), run(credits=6), run(turn=4),
              run('archives'), dict(run('archives'), before=None), run('archives')]
        stats = summarize([game(rs)], self.programs)
        self.assertEqual([stats['remote' + k]['runs'] for k in ('Revisit', 'Comparable', 'Unchanged')], [2, 2, 1])
        self.assertEqual(stats['archivesRevisit']['runs'], 2)
        self.assertEqual(stats['archivesComparable']['runs'], 0)

    def test_pool_only_the_three_transfer_opponents_and_the_neural_runner(self):
        with tempfile.TemporaryDirectory() as tmp:
            dirs = [Path(tmp) / name for name in ('scratch', 'imitation')]
            for directory in dirs:
                directory.mkdir()
                plan = dict(kind='development-run-audit', checkpoints=dict(net=directory.name, past='fixed'),
                            config=dict(seed='d', pool='dev', runAudit=True), games=1, start=0, opponents=OPPONENTS)
                (directory / 'plan.json').write_text(json.dumps(plan))
                for rival in OPPONENTS:
                    with (directory / f'{rival}.jsonl').open('w') as stream:
                        for i, job in enumerate(jobs(rival, 0, 1)):
                            row = game([run(breaker=i == 0 or rival in ('hard', 'medium'))])
                            row.update(job, local=i)
                            row['outcome'].update(schedule=['dev-corp', 'dev-runner'], lists=['x', 'y'],
                                                  corp='c', runner='r', i=candidate_index(rival, i))
                            print(json.dumps(row), file=stream)
            g = report(*dirs)['lanes']['scratch']
            self.assertEqual(g['transfer']['gameBreakerRate'], 1/3)
            self.assertEqual(g['transfer']['deals'], 1)
            self.assertEqual(g['hard']['gameBreakerRate'], 1)
            (dirs[1] / 'hard.jsonl').write_text('')
            with self.assertRaises(ValueError):
                report(*dirs)


if __name__ == '__main__':
    unittest.main()
