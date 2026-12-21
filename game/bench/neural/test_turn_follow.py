from types import SimpleNamespace
from unittest import TestCase
from unittest.mock import patch

import numpy as np

from turn_follow import Follow, rng, stop
from turn_follow_score import decision, effects, forecasts, game


def leaf(v):
    return dict(end=dict(kind='horizon'),two=dict(value=v),rows=10)


class FollowTest(TestCase):
    def test_fixed_world_budget_and_unusable_path(self):
        inputs = {r+str(i):[leaf(0.) for _ in range(n)]
                  for i in (0,1) for r,n in [('wide',4),('cross',2)]}
        inputs['wide1'][2]=leaf(.8)
        inputs['cross0'][0]=leaf(.5)
        inputs['wide0'][1]=leaf(.1)
        x = forecasts(inputs)
        self.assertEqual([x[k]['p'] for k in ('two','four','wide','cross')],[.5,0.,1.,0.])
        self.assertEqual([x[k]['rows'] for k in ('two','four','wide','cross')],[20,40,80,80])
        inputs['wide0'][2] = dict(end=dict(kind='invalid'),rows=0)
        x = forecasts(inputs)
        self.assertIsNone(x['wide']['delta'])
        self.assertEqual(x['cross']['p'],0.)
        self.assertEqual(decision([leaf(.2),dict(end=dict(kind='terminal',winner='runner'))]),(1.,.4))

    def test_truncation_measures_gain_relative_to_its_own_coin(self):
        picks = {k:dict(p=1.) for k in ('two','four','wide','cross')}
        result = effects(picks,0.,np.array([0,1,1,1]),np.zeros(4))
        self.assertEqual(result['changes']['cross'],.5)
        self.assertEqual(result['changes']['short'],0.)
        self.assertEqual(result['changes']['persistence'],.5)
        result = effects(picks,1.,np.array([0,0,0,0]),np.ones(4))
        self.assertEqual(result['limits']['cross'],[-.5,.5])
        self.assertEqual(result['limits']['wide_vs_cross'],[0.,0.])

    def test_prefixes_do_not_mix_with_games_already_past_their_first_difference(self):
        player = object.__new__(Follow)
        player.first = {3:None}
        seen = []
        def inference(frames):
            seen.append([f['i'] for f in frames])
            player.first[1] = None
            return [f['i']*2 for f in frames]
        with patch.object(player,'batch',inference):
            frames = [dict(branch='actual',i=i) for i in (1,3,4)]
            self.assertEqual(player.predict(frames),[2,6,8])
        self.assertEqual(seen,[[1,4],[3]])

    def test_sampler_separation_and_real_suffix(self):
        cfg = dict(jobs=[dict(index=1,turn=3,corp='medium')],seed='secret deal',
                   worlds=0,role='cut1',panel='a')
        changed = dict(cfg,jobs=[dict(index=1,turn=3,corp='hard')],seed='different deal')
        self.assertEqual(rng(cfg,0,'runner',1).random(),rng(changed,0,'runner',1).random())
        self.assertNotEqual(rng(cfg,0,'corp',1).random(),rng(cfg,0,'runner',1).random())
        p = Follow(SimpleNamespace(width=3),cfg)
        p.source(dict(i=0,branch='live',candidate=-1,world=-1,side='runner'))
        p.roots[0] = dict(moves=[5,4])
        f = dict(i=0,branch='actual',candidate=5,world=-1,side='runner',main=True,turn=3)
        k = p.source(f)
        self.assertEqual(p.streams[k].random(),rng(cfg,0,'runner',1).random())
        p.first[0] = {}
        suffix = rng(cfg,0,'suffix',0)
        for _ in range(2):
            self.assertEqual(p.streams[p.source(f)].random(),suffix.random())
        self.assertFalse(stop(dict(turn=5,main=False),3))
        self.assertTrue(stop(dict(turn=5,main=True),3))

    def test_no_root_and_mismatched_history(self):
        end = dict(kind='terminal',winner='runner')
        rows = {r+str(i):dict(root=None,trace='same',turn=3,index=4,corp='hard',
                prefix_rows=40,actual_rows=0,first=None,end=end)
                for r in ('wide','cross','cut','full') for i in (0,1)}
        result = game(rows)
        self.assertEqual(set(result['changes'].values()),{0.})
        self.assertEqual(result['wins']['cross'],1.)
        rows['full1']['trace']='other'
        with self.assertRaisesRegex(ValueError,'no-root'):
            game(rows)
