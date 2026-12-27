"""Endpoint equivalence and paired analysis of the frozen Runner ablations."""
import base64
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import history_split as trial


# Feed the two encoders the same public Runner projections. Keep each
# encoder's own previous selection across a forced Continue and a turn.
TRACE = """
import { observation, words, RunHistory } from '../rust/tensor.ts'

const player = (uid, id) => ({
  identity: { uid, id }, credits: 5, clicks: 0, points: 0, goal: 7, deck: 20,
  handSize: 5, hand: [], discard: [], scored: [], other: [],
})
const corp = player('corp', 'the_syndicate_profit_over_principle')
const runner = player('runner', 'the_catalyst_convention_breaker')
const opponent = { nico_campaign: 2 }
function view(turn, phase, root = 'initial') {
  const access = phase === 'access'
  const running = phase !== 'action'
  return {
    turn, phase, side: 'runner', active: 'runner', decision: 'runner',
    corp, runner: { ...runner, clicks: running ? 3 : 4 }, rig: [], decklist: { sure_gamble: 2 },
    servers: ['hq', 'rd', 'archives', 'remote1'].map(id => ({
      id, ice: [], root: id === 'remote1' ? [{ uid: root }] : [],
    })),
    run: running ? { server: 'hq', phase, position: 0 } : undefined,
    accessing: access ? { from: 'hq', id: 'nico_campaign' } : undefined,
    successfulRun: access, centralRuns: access ? ['hq'] : [],
    actions: access ? [{ kind: 'choice', access: 'trash', creditCost: 2 }, { kind: 'choice', access: 'leave' }]
      : running ? [{ kind: 'continue' }] : [{ kind: 'credit' }, { kind: 'run', server: 'hq' }],
  }
}
const history = new RunHistory()
let prev5, prev6, bypass = 0
const packed = row => Buffer.from(words(row).buffer).toString('base64')
for (const v of [view(1, 'action'), view(1, 'approach-server'), view(1, 'access'),
                 view(2, 'action'), view(2, 'access'), view(3, 'action', 'replacement')]) {
  if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
    bypass++
    continue
  }
  const small = observation(v, opponent, prev5, true, true, true)
  const rich = observation(v, opponent, prev6, true, true, true, history)
  console.log(JSON.stringify([packed(small), packed(rich), bypass]))
  prev5 = small.actions[1]
  prev6 = rich.actions[1]
}
"""


class HistoryTest(unittest.TestCase):
    def test_projection_equivalence_and_selected_history(self):
        frames = subprocess.check_output(['node', '--experimental-strip-types', '--input-type=module', '-'],
                                         cwd=HERE, input=TRACE.encode())
        history = []
        for line in frames.splitlines():
            old, new, bypass = json.loads(line)
            small, rich = [np.frombuffer(base64.b64decode(x), dtype='<i2') for x in (old, new)]
            self.assertEqual(trial.masked(rich, False, False).tobytes(), small.tobytes())
            self.assertEqual(trial.masked(rich, True, True).tobytes(), rich.tobytes())
            a, r = trial.masked(rich, True, False), trial.masked(rich, False, True)
            self.assertFalse(np.any((a != small) & (r != small)))
            np.testing.assert_array_equal(a - small + r, rich)
            board = rich[52:52+32*int(rich[0])].reshape(-1, 32)
            age, = board[board[:, 1] == 16, 17]
            hq, = board[(board[:, 1] == 14) & (board[:, 2] == 1)]
            history.append((age, *hq[16:18], *rich[32:34], board[board[:, 1] == 22, 3].tolist(), bypass))
        # Previous actions use the published Run (3) and Leave (114) codes.
        # Server counters reset each turn. Root age resets only on replacement.
        self.assertEqual(history, [
            (0, 0, 0, 0, 0, [], 0),
            (0, 1, 1, 1, 1, [3], 1),
            (1, 0, 0, 0, 0, [114], 1),
            (1, 1, 1, 1, 1, [3], 1),
            (0, 0, 0, 0, 0, [114], 1),
        ])

    def test_separate_controls_and_capped_nonwins(self):
        jobs, controls = trial.schedule(1), trial.schedule(1, control=True)
        lineup = dict(corp='c', runner='r', schedule=['dev-corp-1-a','dev-runner-1-a'], lists=['x','y'])
        games = [dict(lineup, i=i, winner='corp', reason='points', steps=10,
                      runAudit=dict(runnerTurns=2, runs=[])) for i in range(4)]
        self.assertEqual([j['corp'] for j in jobs], list(trial.OPPONENTS))
        self.assertTrue(all(j['runner']=='hard' for j in controls))
        for group in [jobs, controls]:
            trial.checked(games, group, [lineup])
        g = games[1]
        del g['winner'], g['reason']
        self.assertRaises(ValueError, trial.checked, games, jobs, [lineup])
        g.update(step_cap=trial.LIMIT, steps=trial.LIMIT, turns=12)
        trial.checked(games, jobs, [lineup])
        self.assertEqual(trial.outcomes(g), (0,0,0,1))
        g['lists'] = ['changed', 'y']
        self.assertRaises(ValueError, trial.checked, games, jobs, [lineup])

    def test_group_by_opening_and_keep_hard_separate(self):
        lineups = [dict(schedule=['dev-corp-1-a', 'dev-runner-1-a'], threat=bool(i)) for i in (0,1)]
        plan = dict(config={'seed':'test'}, source='abc', games=2, lineups=lineups)
        result = {}
        for name, _, arm in trial.panels():
            games = []
            for job in trial.schedule(2):
                hard = job['corp'] == 'hard'
                # A pure interaction in transfer: every rival changes on the
                # first opening, none on the second. Hard moves in reverse.
                win = arm == trial.CONTROL or (arm == 'v6' and not hard and job['index']==0) or (
                      arm == 'v5' and hard)
                games.append(dict(winner='runner' if win else 'corp', reason='points',
                                  runAudit=dict(runnerTurns=2, runs=[])))
            result[name] = games
        report = trial.summarize(plan, result)['lanes']['imitation']
        pooled = report['all']['transfer']
        self.assertEqual(pooled['results']['v6']['wins'], 3)
        self.assertEqual(pooled['results'][trial.CONTROL]['wins'], 6)
        interaction = pooled['contrasts']['interaction']
        self.assertEqual(interaction['effect'], .5)
        self.assertAlmostEqual(interaction['paired95'][1], .5 + 1.96*.5)
        self.assertEqual(pooled['contrasts']['age_main']['effect'], .25)
        self.assertEqual(pooled['minus_hard']['v6_minus_v5']['effect'], 1.5)
        self.assertEqual(report['all']['hard']['contrasts']['v6_minus_v5']['effect'], -1.)
        self.assertEqual(report['listed_threat']['transfer']['results']['v6']['wins'], 0)

    def test_modified_control_is_not_a_valid_reference(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            trial.write(root/'experiment.json', dict(config=dict(pool='dev', manual=True),
                                                      games=1, lineups=[{}], arms=trial.ARMS))
            file = trial.CONTROL + '.jsonl'
            (root/file).write_text('original')
            trial.write(root/'verified.json', {f:trial.digest(root/f) for f in ('experiment.json', file)})
            (root/file).write_text('different')
            with self.assertRaisesRegex(ValueError, 'Changed file'):
                trial.load_results(root)


if __name__ == '__main__':
    unittest.main()
