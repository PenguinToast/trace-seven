"""E1481. Post-rollout selection cannot use a winner, future value or seat repair."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

import torch

sys.path.insert(0,str(Path(__file__).resolve().parent))
import fork_sparse_cuda as study
from test_fork_selective import fixture


class SparseUpdate(unittest.TestCase):
    def test_selection_invariant_to_live_stratum_and_late_evidence(self):
        live,seqs = fixture()
        for item,m in zip(live['data'],[.125,.25,None,.5,.75],strict=True):
            if m:
                item['pair'] = replace(item['pair'],mass=m)
        # 1 and 4 tie. Preserve the lower ordinal. Keep repair 1.
        ids = study.choose('mass',live)
        self.assertEqual(ids,[1,3])
        values = {i:(i-1)/4 for i in [0,1,3,4]}
        full = study.fork_update.stage(seqs,study.fork_arena.align(live,seqs,values))
        self.assertEqual(len(study.check(live,seqs,ids,{i:values[i] for i in ids},full)),64)
        for row in live['data']:
            if row:
                row['pair'] = replace(row['pair'],mass=1-row['pair'].mass)
                row['future'] *= -1
        live.pop('replayed')
        live.pop('ends')
        self.assertEqual(study.choose('mass',live),ids)
        live['data'][0]['pair'] = replace(live['data'][0]['pair'],mass=1.)
        with self.assertRaisesRegex(ValueError,'Impossible opening'):
            study.choose('mass',live)

    def test_subtract_shared_learning_before_projecting(self):
        base = torch.tensor([10.,12.])
        full = torch.tensor([8.,12.])
        result = study.deviation(base,full,torch.tensor([9.,12.]))
        self.assertEqual(result,dict(relative_error=.5,projection=.5,cosine=1.))
        self.assertEqual(study.deviation(base,full,torch.tensor([12.,12.]))['projection'],-1.)
        with self.assertRaisesRegex(ValueError,'Degenerate change'):
            study.deviation(base,base,full)
