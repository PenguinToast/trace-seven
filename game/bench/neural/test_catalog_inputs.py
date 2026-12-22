"""E1484. Keep the rules, seen designs and reference trials intact."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

import torch
from torch import nn

sys.path.insert(0, str(Path(__file__).resolve().parent))
import catalog_inputs as trial
from catalog_inputs_score import score
from test_catalog_rivals_score import games


class CardInputs(unittest.TestCase):
    def test_shuffle_within_type_edition_and_seat(self):
        cards = [dict(id=str(i), side='corp', type='asset') for i in range(9)]
        cards[3]['side'] = cards[4]['side'] = 'runner'
        cards[5]['type'] = 'agenda'
        doc = dict(cards=cards, historical=list('12345'), reboot=list('678'))
        order = trial.permutation(doc,1)
        self.assertEqual(order[:7], [0,1,3,2,5,4,6])
        self.assertEqual(sorted(order[7:]), [7,8,9])
        self.assertTrue(all(i!=order[i] for i in [7,8,9]))
        doc['historical'].append('7')
        with self.assertRaisesRegex(ValueError,'partition'):
            trial.permutation(doc,1)

    def test_isolate_lexical_and_residual_features(self):
        net = nn.Module()
        net.design = nn.Embedding(4,3)
        net.text = nn.Linear(3,3)
        net.prints = torch.arange(12, dtype=torch.float32).view(4,3)
        net._catalog = None
        with torch.no_grad():
            net.design.weight[2:].zero_()
        state = torch.random.get_rng_state()
        original = trial.table_hash(net)
        def build(arm):
            return trial.variant(net, arm, [0,1,3,2], torch.tensor([True,False,True]), 2)
        self.assertEqual(build('stats').prints[2:].tolist(), [[0,7,0],[0,10,0]])
        shuffled = build('shuffled')
        self.assertEqual(shuffled.prints[2:].tolist(), [[9,7,11],[6,10,8]])
        self.assertTrue(torch.equal(shuffled.design.weight, net.design.weight))
        fresh = build('fresh')
        self.assertTrue(torch.equal(fresh.prints,net.prints))
        self.assertTrue(torch.equal(fresh.design.weight[:2],net.design.weight[:2]))
        self.assertTrue(torch.equal(fresh.design.weight,build('fresh').design.weight))
        self.assertFalse(torch.equal(fresh.design.weight[2],fresh.design.weight[3]))
        self.assertEqual(trial.table_hash(net),original)
        self.assertTrue(torch.equal(state,torch.random.get_rng_state()))

    @staticmethod
    def tables():
        return [{(r,s,k):deepcopy(rows) for (r,s,a),rows in t.items() if a in ('parent','control')
                 for k in (('control',) if a=='control' else ('parent', *trial.ARMS))}
                for t in games()]

    def test_field_counts_cached_controls_without_replaying_them(self):
        from concurrent.futures import ThreadPoolExecutor
        from tempfile import TemporaryDirectory
        from unittest.mock import patch
        import json
        with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
            folder = Path(tmp)
            table = self.tables()[0]
            baseline = {k:v for k,v in table.items() if k[-1] in ('parent','control')}
            jobs = {a:(a,None) for a in trial.ARMS}
            with patch.object(trial,'ROOT',folder), patch.object(trial.field,'current'), \
                    patch.object(trial.game,'resolve',side_effect=lambda bun,root,pairs:pairs), \
                    patch.object(trial.duel,'collect',side_effect=lambda path,arm,key,pin,simulate:
                        table[key['rival'],key['test_seat'],pin]) as read:
                result = trial.block(None,None,[{}]*24,0,jobs,pool,False,baseline,lambda *args: {})
                self.assertEqual(read.call_count,18)
                self.assertEqual(result,table)
                self.assertFalse(trial.first_draw())
                (folder/'draw-0/partial.json').write_text(json.dumps(dict(
                    key=dict(field=dict(code_inputs=trial.FIRST_CODE)),digest='0'*64)))
                with self.assertRaisesRegex(ValueError,'initial draw'):
                    trial.first_draw()

    def test_gate_whole_trajectory_and_rotation(self):
        tables = self.tables()
        sample = tables[1]['medium','runner','stats'][2]
        sample['digest'] = '0'*64
        with self.assertRaisesRegex(ValueError,'Standard trace'):
            score(tables)
        sample['digest'] = f'{2:064x}'
        with self.assertRaisesRegex(ValueError,'rotation'):
            score(tables[:3])
        del tables[3]['hard','corp','control']
        with self.assertRaisesRegex(ValueError,'reference'):
            score(tables)

    def test_paired_opponents_draws_and_joint_bands(self):
        tables = self.tables()
        for table in tables:
            for rival in ('medium','guarded'):
                table[rival,'runner','parent'][9]['winner'] = 'runner'
            table['hard','runner','fresh'][11]['winner'] = 'runner'
        report = score(tables)
        self.assertEqual((report['games'],report['standard_identical']), (2784,576))
        main = report['measures']['runner']['transfer']['expanded']
        self.assertEqual(main['games'],128)
        d = main['differences']
        self.assertEqual(d['parent-shuffled']['net_by_draw'], [2]*4)
        self.assertEqual(d['fresh-parent']['points'], -6.25)
        self.assertEqual(d['parent-shuffled']['gained'],8)
        self.assertEqual(report['measures']['runner']['hard']['historical']['wins']['fresh'],4)
        joint = report['runner_transfer_joint_95']
        self.assertLessEqual(joint['parent-shuffled'][0],0)
        self.assertEqual(joint['fresh-parent'][1],-joint['parent-shuffled'][0])
