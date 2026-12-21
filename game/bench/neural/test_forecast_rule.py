"""E907. Matched schedules, forecast assignment and replay evidence on CPU."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forecast_parents as parents
import forecast_rule as rule
from forecast_rule import digest
import stream_epoch
from test_shared_epoch import marker


def log(record):
    """One full graph and one dynamic remainder in each learning pass."""
    rows = marker()
    rows[-4].update(games=432, iteration=0, teacher_free=True)
    labels = dict(games=432, lessons=2, rows=1030, weights=[125, 100, 80, 64],
                  menus_sha256=digest(b'labels'), corp=dict(voluntary=210, eligible=16),
                  runner=dict(voluntary=390, eligible=52))
    rows[-1]['shared']['library'] = stream_epoch.LIBRARIES['cuda']
    rows[-1].update(warm_rate=record, future_labels=labels)
    for i, row in enumerate(rows[-3:-1], 1):
        row['ppo']['forecast'] = dict(mode=record['forecast'], eligible=68,
                                      zero_error=30.+1e-6*i, squared_error=25./i, steps=2*i)
    return rows


class ForecastRuleTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(TemporaryDirectory()))
        self.parents = {}
        for i, (job, seed) in enumerate(rule.SEEDS.items()):
            self.parents[job] = dict(seed=seed[0]-100, checkpoint=digest(job.encode()),
                                     rate=3e-6, workload=digest(bytes([i])), adam_steps=90000+i)
        # Isolate the rule from archive extraction. forecast_parents authenticates
        # the source report before returning this two-parent mapping.
        self.enterContext(patch.object(parents, 'decode', return_value=self.parents))
        adapter = {}
        exec(rule.binding(b'fixture'), adapter)
        self.course = adapter['course']
        self.assertIs(adapter['restore'], parents.restore)
        self.assertIs(adapter['verify'], rule.verify)

    def test_crossed_arms_differ_only_in_backpropagation(self):
        for name, seeds in rule.SEEDS.items():
            pair = [self.course.assignment(seeds[i], lane, rule.WORKLOADS[f'{name}-{i}'])
                    for i, lane in enumerate(rule.LANES)]
            self.assertEqual([rule.forecast_mode(p) for p in pair],
                             ['probe', 'shared'] if name == 'forecast-a' else ['shared', 'probe'])
            for p in pair:
                self.assertEqual(p['parent'], self.parents[name])
                del p['forecast']
            self.assertEqual(*pair)
            with self.assertRaises(ValueError):
                self.course.assignment(seeds[0], 'lane0', pair[0]['parent']['workload'])
            with patch.dict(rule.SEEDS, {name: (seeds[0], seeds[0]+1)}), self.assertRaises(ValueError):
                rule.binding(b'fixture')

    def test_admission_rechecks_both_schedules_and_the_cpu_deal_namespace(self):
        job, lane = 'forecast-a', 'lane1'
        root = self.root/'.neural'/job
        root.mkdir(parents=True)
        rounds = [dict(seed=f'{job}-0/{i}/0', games=2) for i in range(4)]
        raw = json.dumps(dict(rounds=rounds)).encode()
        for arm in rule.LANES:
            (root/(arm+'-workload.json')).write_bytes(raw)
        args = SimpleNamespace(seed=rule.SEEDS[job][1], device='cpu', output=root/lane,
                               checkpoint=root/'scratch.pt', workload=root/(lane+'-workload.json'),
                               iterations=4, parallel=2, audit_workers=2, transfer=False, lr=3e-6,
                               epochs=2, length=16, batch=1024, kl_penalty=.2, entropy=.003,
                               forced_passes=True, current_links=True, ppo_no_prefill=True,
                               stream_audit=True, persistent_audit=True, overlap_credit=True,
                               catalogue_padding=True, packed_rollout=True, defer_hashes=True,
                               repair_mismatches=True)
        args.checkpoint.write_bytes(job.encode())
        with patch.object(parents, 'admit') as admit:
            call = (args, dict(profile=rule.PROFILE), raw, rounds)
            record = self.course.admit(*call)
            admit.assert_called_once_with(self.parents[job], job, job.encode())
            self.assertEqual(self.course.ppo_args(args, record), args)
            with self.assertRaises(ValueError):
                self.course.ppo_args(args, dict(record, forecast='probe'))
            with patch.dict(rounds[0], seed=job+'-1/0/0'), self.assertRaises(ValueError):
                self.course.admit(*call)
            (root/'lane0-workload.json').write_bytes(raw+b' ')
            with self.assertRaises(ValueError):
                self.course.admit(*call)
        with self.assertRaises(ValueError):
            rule.check_workloads(job, lane, raw, raw, False)

    def test_full_and_partial_batches_must_cover_the_same_targets_in_both_passes(self):
        seed = rule.SEEDS['forecast-b'][0]
        rows = log(self.course.assignment(seed, 'lane0', rule.WORKLOADS['forecast-b-0']))
        self.assertIs(rule.verify(rows), rows[-1]['ordered_ppo'])
        for path, value in (
            ((-1, 'future_labels', 'weights'), [125, 80, 100, 64]),
            ((-1, 'future_labels', 'lessons'), 0),
            ((-1, 'future_labels', 'rows'), 1024),
            ((-1, 'future_labels', 'corp', 'voluntary'), 16),
            ((-1, 'future_labels', 'menus_sha256'), 'broken'),
            ((-1, 'shared', 'passes', 1, 'steps'), 1),
            ((-3, 'ppo', 'forecast', 'steps'), 6),
            ((-2, 'ppo', 'forecast', 'steps'), 3),
            ((-2, 'ppo', 'forecast', 'mode'), 'probe'),
            ((-2, 'ppo', 'forecast', 'eligible'), 67),
            ((-2, 'ppo', 'forecast', 'zero_error'), 29.),
            ((-3, 'ppo', 'forecast', 'squared_error'), float('nan')),
        ):
            changed = cursor = deepcopy(rows)
            for key in path[:-1]:
                cursor = cursor[key]
            cursor[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(ValueError):
                rule.verify(changed)

    def test_terminal_head_age_and_first_menu_match_are_mandatory(self):
        job = 'forecast-a'
        root = self.root/'.neural'/job
        (root/'lane0').mkdir(parents=True)
        seed, pin = rule.SEEDS[job][0], rule.WORKLOADS[job+'-1']
        record = self.course.assignment(seed, 'lane1', pin)
        timer = log(record)[-1]
        (root/'lane1.log').write_text((json.dumps(timer)+'\n')*40, encoding='utf8')
        marker_path = root/'lane0'/'0000.ready.json'
        first = log(self.course.assignment(seed, 'lane0', pin))
        marker_path.write_text(json.dumps(dict(log=first)), encoding='utf8')
        saved = dict(seed=seed, workload_sha256=pin, checkpoint_sha256=record['parent']['checkpoint'],
                     checkpoint=str(root/'scratch.pt'), lr=3e-6, entropy=.003, epochs=2,
                     iterations=40, ppo_no_prefill=True)
        head = dict(mode='shared', next=40, width=192, weight=.02, rate=.0003, steps=160)
        meta = dict(source=saved['checkpoint'], ppo_no_prefill=True, warm_rate=record, forecast=head)
        call = (root/'lane1', saved, meta, 40, None)
        self.course.check_conversion(*call)
        with patch.dict(head, steps=159), self.assertRaises(ValueError):
            self.course.check_conversion(*call)
        first[-1]['future_labels']['menus_sha256'] = digest(b'changed')
        marker_path.write_text(json.dumps(dict(log=first)), encoding='utf8')
        with self.assertRaisesRegex(ValueError, 'Unmatched first'):
            self.course.check_conversion(*call)


if __name__ == '__main__':
    unittest.main()
