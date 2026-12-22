"""Check omitted peer moves, return to original control and paired histories."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turn_peer as worker
import turn_peer_read as reader


def run(first=True, differ=True):
    own = np.log(np.asarray([.6,.3,.1], dtype=np.float32))
    forms = dict(grid='a', corp='medium', index=0)
    for arm in worker.ARMS:
        runner = worker.Runner(arm, None)
        def click(turn, step, offered, peer_scores, peer_sample, *, main=True):
            frame = dict(kind='decision', side='runner', branch='live', row=str(step), turn=turn,
                         steps=step, main=main, root=offered, clicks=3, count=3, kinds=['run','play','draw'])
            return runner.act(frame, [own,peer_scores], [0,peer_sample], .05)
        # Turn two is too early. The first eligible round proposes an included action.
        assert click(2, 5, True, own[::-1], 2) == 0
        assert click(3, 9, True, own, 0) == 0
        click(4, 12, True, own[::-1] if first else own, 0)
        click(4, 13, False, own, 0)
        click(5, 16, False, own, int(differ), main=False)
        click(5, 17, True, own, 0)
        assert click(6, 19, True, own, 1) == 0
        runner.finish(dict(steps=20, kind='terminal', branch='live', winner='runner'))
        forms[arm] = runner.end
        forms.update(offers=runner.offers, root=runner.root)
    return json.loads(json.dumps(forms))


class PeerTrial(unittest.TestCase):
    def test_rank_two_can_be_omitted_and_ties_keep_first(self):
        self.assertEqual(worker.proposals([2,1,0],[1,3,2],2), [2,0,1])
        self.assertEqual(worker.proposals([2,2,0],[1,1,0],0), [0,1,0])
        self.assertEqual(worker.proposals([2,2,0],[1,0,3],1), [1,0,2])

    def test_reactions_in_window_and_ineligible_games(self):
        yes, no = run(), run(first=False)
        worker.check(yes)
        worker.check(no)
        self.assertEqual([yes[k]['opening'] for k in worker.ARMS], [0,1,2]*2)
        self.assertEqual([o['turn'] for o in yes['offers']], [3,4])
        self.assertEqual(yes['c1']['peer'], [1,2])
        self.assertIsNone(no['root'])
        s = reader.support([yes,no])
        self.assertEqual((s['games'],s['opened'],s['different_kind'],s['median_rank']), (2,1,1,3))
        self.assertEqual(s['follow']['c'], dict(changed=1,first_next=1,main=[1,1],both_main=1))
        self.assertAlmostEqual(s['own']['median'], .1)
        self.assertAlmostEqual(s['unit']['median'], 1/(6**.6+3**.6+1))
        self.assertEqual(reader.support([no])['opened'], 0)

    def test_reject_mismatched_moves_and_hidden_changes(self):
        base = run()
        for arm, key, replacement in [('c0','opening',1), ('a0','peer',[1,0]),
                                     ('a1','first',dict(base['a1']['first'], prefix='bad'))]:
            row = deepcopy(base)
            row[arm][key] = replacement
            with self.assertRaises(ValueError):
                worker.check(row)
        base['offers'][0]['draw'] = .99
        with self.assertRaisesRegex(ValueError, 'proposal'):
            worker.check(base)
        no = run(first=False)
        no['a1']['winner'] = 'corp'
        with self.assertRaisesRegex(ValueError, 'proposal'):
            worker.check(no)

    def test_no_change_when_samples_agree_and_no_missing_groups(self):
        row = run(differ=False)
        worker.check(row)
        row['b1']['digest'] = 'changed'
        with self.assertRaisesRegex(ValueError, 'decision'):
            worker.check(row)
        with self.assertRaisesRegex(ValueError, 'Partial'):
            reader.verify(dict(schedule=worker.config('a',0), rows=[], elapsed=1), 'a',0)


if __name__ == '__main__':
    unittest.main()
