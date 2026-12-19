"""Verify E546 mode, counter continuity and optimizer evidence without model files."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import switch_plan as plan
import switch_results as results
from test_ordered_submit import marker
from test_span_results import panels
from test_switch_clock import fixture


def evidence(name, *, restart=None, swapped=False):
    files = {}
    for lane, seed in zip(results.base.LANES, results.SEEDS[name], strict=True):
        raw = files[lane+'-workload.json'] = (name+lane).encode()
        rate = results.assignment(seed, lane, results.digest(raw))
        for i in range(40):
            if i == 0 or i == restart:
                fast = stock = dynamic = 0
            combo = (i//5 in (1, 2, 4, 7)) != (name == 'switch-b')
            if swapped:
                combo = not combo
            log = marker(129, [128, 1] if combo else None)
            log[0].update(streamed=True, replayed=0)
            log[1].update(iteration=i, teacher_free=True, games=432)
            proof = None
            if combo:
                proof = dict(ordered=[log[-1]['ordered_ppo']['observations'], log[1]['decisions']],
                             wide=[0, 0], dynamic=[0, 0], discarded=[0, 0], frames=[4, 0, 0],
                             before=[fast, stock, dynamic], guard_s=.2)
                fast += 4
            else:
                stock += 5
                dynamic += 1
            log.insert(1, dict(oom=0, dynamic=dynamic, replays=stock+fast if combo else stock))
            log[-1].update(warm_rate=rate, effective_lr=3e-6, ordered_actor=proof, epochs_s=[3., 4.])
            segment = 2 if restart and i >= restart else 1
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=log, segment=segment)).encode()
    return files


class SwitchResults(unittest.TestCase):
    def test_protocol_and_parent_binding(self):
        import retire_rounds
        self.assertIs(retire_rounds.window_reader(plan.TARGET.name), results)
        self.assertEqual(results.protocol().launch, plan.LAUNCH)
        for job, seeds in plan.SEEDS.items():
            for lane, seed in zip(results.base.LANES, seeds, strict=True):
                record = results.assignment(seed, lane, 'raw')
                self.assertEqual(record['parent']['checkpoint'], plan.PARENTS[job])
                self.assertEqual(record['rate'], 3e-6)
                with self.assertRaises(ValueError):
                    results.assignment(seed, 'lane1' if lane == 'lane0' else 'lane0', 'raw')
        with patch.dict(plan.WORKLOADS, {'switch-b-1': plan.WORKLOADS['switch-a-0']}):
            with self.assertRaisesRegex(ValueError, 'workloads'):
                results.protocol()
        with patch.dict(plan.SCRIPTS, {'ordered_submit.py': 'changed'}):
            with self.assertRaisesRegex(ValueError, 'verifier'):
                results.protocol()

    def test_cross_period_graph_history_restart_and_corruption(self):
        files = evidence('switch-a', restart=12)
        run = results.training(files, 'switch-a', 'lane0')
        self.assertEqual(run['modes']['combo']['batches'], 20*258)
        self.assertEqual(run['adam_steps']['16']-run['adam_steps']['0'], 16*258)
        key = 'lane0/0005.ready.json'
        original = files[key]
        for edit in (lambda log: log[-1]['ordered_submit'].update(queued=False),
                     lambda log: log[-1]['warm_rate']['parent'].update(adam_steps=1),
                     lambda log: log[-1]['ordered_submit']['passes'][1].update(optimizer_tensors=299),
                     # Keep the graph total correct but shift a replay across backend counters.
                     lambda log: log[-1]['ordered_actor'].update(before=[1, 24, 5])):
            doc = json.loads(original)
            edit(doc['log'])
            files[key] = json.dumps(doc).encode()
            with self.assertRaises(ValueError):
                results.training(files, 'switch-a', 'lane0')
        with patch.object(results.switch_overlay, 'MODES', tuple(not m for m in results.switch_overlay.MODES)):
            with self.assertRaisesRegex(ValueError, 'Unexpected switch period'):
                results.training(evidence('switch-b', swapped=True), 'switch-b', 'lane1')

    def test_four_independent_streams_one_clock_and_two_development_grids(self):
        scores, changes = panels()
        scores = {k.replace('120', '16').replace('240', '40'): v for k, v in scores.items()}
        changes = {k.replace('120', '16').replace('240', '40'): v for k, v in changes.items()}
        studies, _ = fixture()
        devices = []
        for i, (name, seeds) in enumerate(results.SEEDS.items()):
            files = evidence(name)
            detail = results.detail(files, scores, name=name)
            runs = {}
            for lane, data in detail['training'].items():
                choices = data['choices']
                studies[i]['performance'][lane].update(decisions=sum(choices),
                    epoch2=[dict(iteration=j, choices=v) for j, v in enumerate(choices)])
                runs[lane] = dict(games=17280, decisions=sum(choices))
            devices.append(dict(slot=i, job=name, seeds=seeds, initial=plan.PARENTS[name], detail=detail,
                rows=results.base.compare(scores, changes, seeds), training=runs, resumed=False,
                totals=dict(games=34560, seconds=810, through_panels_s=1200),
                coverage={lane: dict(backward=40*258) for lane in runs},
                controls={k: name+k for k in results.FINAL},
                openings={lane: dict.fromkeys(('rollout', 'actions', 'behavior'), name+lane) for lane in runs},
                window=dict(measured={k: name+str(k) for k in range(5)},
                            omitted_commitments={k: name+str(k) for k in range(5, 81)})))
        result = results.summarize(devices, studies)
        self.assertEqual(result['pooled']['games'], 69120)
        self.assertEqual(result['switch']['pooled']['interior']['combo']['games'], 48*432)
        medium = next(r for r in result['summary'] if r['opponent'] == 'medium')
        self.assertEqual([medium[k] for k in ('games', 'hard_control', 'direct', 'at16', 'at40')],
                         [576, 288, 0, 192, 192])
        devices[0].update(resumed=True, totals=None)
        result = results.summarize(devices, studies)
        self.assertIsNone(result['switch'])
        self.assertIsNone(result['pooled'])
        devices[0]['openings']['lane0'] = devices[1]['openings']['lane0']
        with self.assertRaisesRegex(ValueError, 'reused stream'):
            results.summarize(devices, studies)


if __name__ == '__main__':
    unittest.main()
