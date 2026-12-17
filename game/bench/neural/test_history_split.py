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


# Use successive decisions of a real manual game. Keep separate actual
# previous selections, including after skipped Continue prompts.
TRACE = """
import { Match } from '../../engine.ts'
import { matchups } from './decks.ts'
import { observation, words, RunHistory } from '../rust/tensor.ts'

const [c,r]=matchups('dev')[0]
const g = new Match('split-test/2', c, r, undefined, undefined, false, c.format,
  {corp:{manualWindows:true},runner:{manualWindows:true}},'headless')
const history = new RunHistory()
let prev5,prev6, bypass=0
const packed = row => Buffer.from(words(row).buffer).toString('base64')
for (let i=0; i<260 && !g.winner; i++) {
  const side=g.actingSeat, v=g.project(side), a=v.actions
  const pick=(...list)=>list.map(f=>a.findIndex(f)).find(j=>j>=0)??0
  const j=pick(x=>x.kind==='keep', x=>x.kind==='play' && x.server==='new',
    x=>x.kind==='run' && x.server==='hq', x=>x.kind==='credit', x=>x.kind==='continue')
  if(side==='runner') {
    if (a.length === 1 && a[0].kind === 'continue') bypass++
    else {
      const small=observation(v,c.cards,prev5,true,true,true)
      const rich=observation(v,c.cards,prev6,true,true,true,history)
      console.log(JSON.stringify([packed(small),packed(rich),bypass]))
      prev5=small.actions[j]; prev6=rich.actions[j]
      if (bypass && rich.board.some(b=>b[1]===16 && b[17]>0) &&
          rich.board.some(b=>b[1]===14 && b[17]>0)) break
    }
  }
  g.apply(side,a[j].key)
}
"""


class HistoryTest(unittest.TestCase):
    def test_projection_equivalence_and_selected_history(self):
        frames = subprocess.check_output(['node', '--experimental-strip-types', '--input-type=module', '-'],
                                         cwd=HERE, input=TRACE.encode())
        age = runs = previous = bypass = 0
        for line in frames.splitlines():
            old, new, bypass = json.loads(line)
            small, rich = [np.frombuffer(base64.b64decode(x), dtype='<i2') for x in (old, new)]
            self.assertEqual(trial.masked(rich, False, False).tobytes(), small.tobytes())
            self.assertEqual(trial.masked(rich, True, True).tobytes(), rich.tobytes())
            a, r = trial.masked(rich, True, False), trial.masked(rich, False, True)
            self.assertFalse(np.any((a != small) & (r != small)))
            np.testing.assert_array_equal(a - small + r, rich)
            board = rich[52:52+32*int(rich[0])].reshape(-1, 32)
            age += int((board[board[:,1] == 16, 17] > 0).any())
            runs += int((board[board[:,1] == 14, 17] > 0).any() and rich[32])
            previous += int((board[:,1] == 22).any())
        self.assertTrue(age and runs and previous and bypass)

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
