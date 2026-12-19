"""Offline E475 checks using paired development panels and synthetic receipts."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import duplex_evidence
import warm_plan as plan
import warm_results as results
from test_duplex_evidence import fixture
from test_tail_results import pair


def fork(slot):
    job = tuple(results.SEEDS)[slot]
    seed = results.SEEDS[job][0]
    files, panels = pair(slot)
    for lane in results.base.LANES:
        record = results.warm_rate.assignment(seed, lane, results.digest(files[lane+'-workload.json']))
        for i in range(40):
            timer = dict(effective_lr=record['rate'], warm_rate=record, ppo_no_prefill=True,
                         ordered_ppo=dict(passes=[dict(backward=3), dict(backward=4)]))
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=[dict(iteration=i), timer]))
    return files, panels


def child(slot):
    """Use a short two-segment lane, including a verified repair in the first update."""
    case = fixture(slot, recovery=True)
    job, seed, lane = 'warm-a', 673, f'lane{slot}'
    files, hashes, queue = case['files'], case['hashes'], case['queue']
    protocol = replace(results.protocol(), rounds=4)
    parent = plan.PARENTS[job]
    queue.update(args=['.neural/'+job], parent=parent)
    hashes['scratch.pt'] = parent

    def save(k, doc):
        files[k] = json.dumps(doc).encode()
        hashes[k] = results.digest(files[k])

    workload = lane+'-workload.json'
    spec = json.loads(files[workload])
    for i, row in enumerate(spec['rounds']):
        row['seed'] = f'{job}-0/{i}/0'
    for k in results.base.LANES:
        save(k+'-workload.json', spec)
    save('experiment.json', dict(parent=parent, initial=parent, profile='v9-pass', teacher_free=True,
                                 simultaneous=True, seeds=[seed, seed],
                                 workloads={job+'-0': hashes[workload], job+'-1': hashes[workload]}))
    rounds = results.heads.workload(files[workload], job+'-0', protocol, links='current')
    identity, settings = bounded.worker(queue, hashes, lane, seed, protocol=protocol, workload=workload)
    save(lane+'/args.json', settings)
    record = results.warm_rate.assignment(seed, lane, hashes[workload])
    records = []
    for i, r in enumerate(rounds):
        key = f'{lane}/{i:04d}'
        ready = json.loads(files[key+'.ready.json'])
        ready['identity'] = identity
        save(key+'.json', r)
        ready['files']['.json'] = hashes[key+'.json']
        ready['files']['args.json'] = hashes[lane+'/args.json']
        if not i:
            for suffix in ('.retry.json', '.referee.json'):
                save(key+suffix, dict(json.loads(files[key+suffix]), seed=r['seed']))
                ready['files']['0000'+suffix] = hashes[key+suffix]
        ready['log'][-1].update(warm_rate=record, effective_lr=record['rate'])
        records.extend(ready['log'])
        save(key+'.ready.json', ready)
    files[lane+'.log'] = b'\n'.join(json.dumps(r).encode() for r in records)
    return dict(case, rounds=rounds, seed=seed, protocol=protocol, seeds=results.SEEDS, matched=True)


class WarmResults(unittest.TestCase):
    def test_pins_and_both_rates_on_resumed_receipts(self):
        self.assertEqual(results.base.study_for(plan.TARGET), results.protocol())
        with patch.dict(plan.PARENTS, {'warm-b': plan.PARENTS['warm-a']}), self.assertRaises(ValueError):
            results.protocol()
        with patch.dict(plan.TREATMENT, {'warm-b': 1}), self.assertRaises(ValueError):
            results.protocol()
        openings = []
        for slot in (0, 1):
            data = child(slot)
            stats, first = duplex_evidence.verify_lane(**data)
            self.assertEqual((stats['segments'], stats['replayed'], stats['disputed']), (2, 2, 1))
            openings.append(first)
            self.assertEqual(json.loads(data['files'][f'lane{slot}/args.json'])['lr'], 3e-6)
            with self.assertRaisesRegex(ValueError, 'transfer'):
                duplex_evidence.verify_lane(**dict(data, protocol=duplex_evidence.PROTOCOL))
            data['hashes']['scratch.pt'] = plan.PARENTS['warm-b']
            with self.assertRaisesRegex(ValueError, 'warm parent'):
                duplex_evidence.verify_lane(**data)
        self.assertEqual(*openings)

    def test_changed_rate_age_or_early_timer_cannot_hide_behind_final_checkpoint(self):
        for slot, key in enumerate(('lane1/0000.ready.json', 'lane0/0039.ready.json')):
            files, panels = fork(slot)
            timer = json.loads(files[key])['log'][-1]
            record = timer['warm_rate']
            for change in (dict(effective_lr=3e-6), dict(warm_rate=dict(record, workload='x')),
                           dict(warm_rate=dict(record, parent=dict(record['parent'], adam_steps=0)))):
                with self.subTest(slot=slot, change=change), self.assertRaises(ValueError):
                    files[key] = json.dumps(dict(log=[dict(timer, **change)]))
                    results.detail(files, panels, slot=slot)
            with self.assertRaises(ValueError):
                bounded.check_boost_timer(timer, 'lane0', 0, duplex_evidence.PROTOCOL)

    def test_pair_direction_cumulative_age_and_distinct_parents(self):
        devices = []
        for slot, (job, seeds) in enumerate(results.SEEDS.items()):
            detail = results.detail(*fork(slot), slot=slot)
            lower = detail['training']['lower']
            self.assertEqual(lower['lane'], f'lane{1-slot}')
            start = (15112, 15522)[slot]
            self.assertEqual(lower['adam_steps'], {'0': start, '16': start+112, '40': start+280})
            d = dict(slot=slot, job=job, seeds=seeds, initial=plan.PARENTS[job], resumed=False,
                     controls={k: job+k for k in results.FINAL}, detail=detail,
                     openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), job)
                               for k in results.base.LANES},
                     training={k: dict(decisions=100) for k in results.base.LANES},
                     totals=dict(games=34560, seconds=1800))
            for t in ('midpoints', 'endpoints'):
                d[t] = {k: job+k+t for k in results.base.LANES}
            devices.append(d)
        report = results.summarize(devices)
        self.assertEqual(report['pooled']['games'], 69120)
        self.assertEqual(len(report['summary']), 24)
        self.assertEqual(devices[0]['detail']['rows'], devices[1]['detail']['rows'])
        field, = (r for r in devices[0]['detail']['rows']
                  if (r['update'], r['seat'], r['opponent']) == (40, 'runner', 'medium+guarded'))
        self.assertEqual((field['lower_caps'], field['gains'], field['losses']), (1, 15, 0))
        devices[1]['resumed'] = True
        self.assertIsNone(results.summarize(devices)['pooled'])
        for key, value in [('initial', devices[0]['initial']), ('openings', devices[0]['openings'])]:
            with self.assertRaises(ValueError):
                results.summarize([devices[0], dict(devices[1], **{key: value})])
        devices[1]['openings']['lane1']['actions'] = 'other'
        with self.assertRaises(ValueError):
            results.summarize(devices)


if __name__ == '__main__':
    unittest.main()
