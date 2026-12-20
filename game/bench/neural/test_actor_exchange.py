"""Balanced crossover and isolation of each actor graph."""
from pathlib import Path
import sys
import unittest
from types import SimpleNamespace as Bag
from unittest.mock import Mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import Exchange, aggregate, ordered


class TestExchange(unittest.TestCase):
    def test_exposure_and_warm_comparison(self):
        rows = []
        for slot, arm in enumerate('ab'):
            pattern = [ordered(slot, i) for i in range(12)]
            self.assertEqual(sum(pattern[:2]), 1)
            self.assertEqual(sum(pattern[2:]), 5)
            self.assertEqual([sum(pattern[i:i+2]) for i in range(0, 12, 2)], [1]*6)
            rows.extend(dict(arm=arm, ordered=flag, iteration=i, neural_steps=10, choices=5,
                             inference_s=500 if i < 2 else 1, rollout_s=2) for i, flag in enumerate(pattern))
        result = aggregate(rows)
        self.assertEqual(result['ordered'], result['stock'])
        self.assertEqual(result['ordered']['decisions_s'], 2.5)
        self.assertEqual(result['ordered']['per_million_rows'], 100000)
        rows[1]['ordered'], rows[13]['ordered'] = rows[13]['ordered'], rows[1]['ordered']
        with self.assertRaises(ValueError):
            aggregate(rows)

    def test_stock_uses_original_graph_and_advances_only_its_counters(self):
        actor = Exchange.__new__(Exchange)
        actor.slot, actor.proofs, actor.play = 1, [], Mock()
        actor.session = Bag(stock=Bag(replays=7), fast=Bag(replays=4), previous=[4, 2, 0],
                            fallback=1, ledger=Bag(games={}), oom=())
        graphs = {'net': actor.session}
        actor({}, [], {}, graphs=graphs, simulator=None, packed_rollout=True, sample=True, record=True)
        self.assertIs(actor.play.call_args.kwargs['graphs']['net'], actor.session.stock)
        self.assertIs(graphs['net'], actor.session)
        actor.finish({})
        self.assertEqual(actor.proofs[0]['frames'], [0, 5, 1])
        self.assertEqual(actor.session.previous, [4, 7, 1])
        self.assertTrue(actor.enabled())


if __name__ == '__main__':
    unittest.main()
