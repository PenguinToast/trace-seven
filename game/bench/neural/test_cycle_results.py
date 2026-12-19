"""E372 schedule, terminal evidence and paired GPU accounting."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cycle_results as cr
from test_duplex_clock import fixture


def commit():
    raw = json.dumps(dict(native_s=9., recovery_s=.2, audit_s=1., replayed=[3], disputed=[],
                          checked=[dict(deal=3, digest='x', steps=120)])).encode()
    marker = dict(files={'.json': 'round', '.choices.json': 'actions', '.audit.json': cr.digest(raw),
                         '.pt': 'weights', '.provisional.json': 'original'},
                  identity=dict(workload='w'), cpu=[1], cuda=[2], shuffle=[3],
                  log=[dict(iteration=0, rollout_sha256='a', behavior_sha256='b', decisions_per_second=4.),
                       dict(ppo=dict(choices=5, policy_loss=.1)), dict(ppo=dict(choices=5, policy_loss=.2))])
    return raw, marker


def signed(raw, marker):
    return cr.proof({'r.audit.json': raw, 'r.ready.json': json.dumps(marker)}, 'r')


def sample(slot, mode, seconds, start, n, util):
    openings = {k: dict.fromkeys(('rollout', 'actions', 'behavior'), (slot, k)) for k in range(2)}
    return dict(slot=slot, job=f'job{slot}', seeds=(2*slot, 2*slot+1), queue='q', initial='x',
                openings=openings, endpoints={k: str((slot, k)) for k in range(2)},
                mode=mode, proof=[signed(*commit())], window=dict(start=start, end=start+seconds),
                totals=dict(seconds=seconds, games=3456), training={'lane0': dict(decisions=100)},
                intervals=dict(learning_only_s=seconds), waits=dict(learning_s=1.),
                child_seconds=dict(rollout_s=seconds+10), phases={},
                samples=dict(sampled_s=seconds-2, samples=n, gpu=dict(util_pct=dict(mean=util))))


class CycleResults(unittest.TestCase):
    def test_proof_excludes_only_audit_clocks_and_iteration_rate(self):
        raw, marker = commit()
        reference = signed(raw, marker)
        changed = json.dumps(dict(json.loads(raw), native_s=12., recovery_s=0., audit_s=2.)).encode()
        with self.assertRaisesRegex(ValueError, 'raw audit'):
            signed(changed, marker)
        marker['files']['.audit.json'] = cr.digest(changed)
        marker['log'][0]['decisions_per_second'] = 9.
        self.assertEqual(signed(changed, marker), reference)
        for change in ({'replayed': []}, {'checked': []}, {'disputed': [3]}, {'other_s': 0}):
            body = json.dumps(dict(json.loads(raw), **change)).encode()
            marker['files']['.audit.json'] = cr.digest(body)
            self.assertNotEqual(signed(body, marker), reference)
        for edit in (lambda m: m['identity'].update(workload='new'),
                     lambda m: m['cuda'].append(5),
                     lambda m: m['log'][0].update(behavior_sha256='x'),
                     lambda m: m['log'][0].update(rollout_sha256='x'),
                     lambda m: m['log'][1]['ppo'].update(policy_loss=0.),
                     lambda m: m['log'][2]['ppo'].update(choices=4)):
            _, marker = commit()
            edit(marker)
            self.assertNotEqual(signed(raw, marker), reference)
        for key in ('.pt', '.json', '.choices.json', '.provisional.json'):
            _, marker = commit()
            marker['files'][key] = 'other'
            self.assertNotEqual(signed(raw, marker), reference)

    def test_schedule_checks_gate_not_just_reported_overlap(self):
        clock, files, runs = fixture()
        totals, intervals, waits = cr.schedule(clock, files, runs, 'overlap')
        self.assertEqual(sum(intervals.values()), totals['seconds'])
        self.assertEqual(intervals['both_s'], 49.)
        self.assertEqual(waits['rollout_s'], 3.5)
        with self.assertRaisesRegex(ValueError, 'prior save'):
            cr.schedule(clock, files, runs, 'serial')
        # Spread the same intervals until each collector starts at the preceding save.
        for slot, child in enumerate(clock['runs']):
            child['startup_s'] += slot*7
            for e in child['events']:
                e['clock'] += 7*e['index']
            for i in range(4):
                key = f'lane{slot}/{i:04d}.ready.json'
                marker = json.loads(files[key])
                marker['wall_s'] += 7*(2*i+slot)
                files[key] = json.dumps(marker)
            runs[f'lane{slot}']['wall_s'] = marker['wall_s']
        for field in ('end', 'unix_end', 'seconds'):
            clock[field] += 49.
        clock['overlap_s'] = 0.
        self.assertEqual(cr.schedule(clock, files, runs, 'serial')[0]['seconds'], 141.)
        with self.assertRaisesRegex(ValueError, 'No simultaneous'):
            cr.schedule(clock, files, runs, 'overlap')
        with patch.object(cr.duplex_clock, 'verify', return_value=dict(totals, overlap_s=0.)):
            clock['runs'][1]['events'][0]['clock'] -= .01
            with self.assertRaisesRegex(ValueError, 'prior save'):
                cr.schedule(clock, files, runs, 'serial')

    def test_sequence_receipts_same_job_names_bound_to_plan_and_attempt(self):
        with TemporaryDirectory() as tmp:
            log = Path(tmp)/'combined.log'
            text = ''
            for i, root in enumerate(cr.cycle_plan.TARGETS):
                text += f'dual plan {root.name} {cr.cycle_plan.LAUNCHES[i]}\nattempt {root}/attempt-{i}\n'
                for slot, name in enumerate(cr.base.SEEDS):
                    text += f'device {slot} {name} 100\n{name} completed 2 8 {str(i)*64} 200\n'
            log.write_text(text)
            with patch.object(cr.cycle_plan, 'build'), patch.object(cr.heads, 'plan',
                    return_value=([dict(name=k) for k in cr.base.SEEDS], {})), \
                    patch.object(cr, 'device', side_effect=lambda a, j, sha, *args: sha):
                for i, root in enumerate(cr.cycle_plan.TARGETS):
                    self.assertEqual(cr._campaign(root/f'attempt-{i}', i, log), [str(i)*64]*2)
                    with self.assertRaises(ValueError):
                        cr._campaign(root/f'attempt-{1-i}', i, log)

    def test_marker_args_and_assignment_must_agree(self):
        job = dict(name='duplex-b', args=['trial', 'out', '--duplex', '--cycle', 'serial', '--scratch', 'p'])
        queue = dict(args=['out', '--duplex', '--scratch', 'p'])
        files = {'cycle.json': '{"cycle":"serial"}'}
        self.assertEqual(cr._mode(job, files, queue, 1, 1), 'serial')
        with self.assertRaises(ValueError):
            cr._mode(job, files, queue, 0, 1)
        with self.assertRaises(ValueError):
            cr._mode(job, files, dict(args=job['args'][1:]), 1, 1)
        with self.assertRaises(ValueError):
            cr._mode(job, {'cycle.json': '{"cycle":"overlap"}'}, queue, 1, 1)
        with self.assertRaises(ValueError):
            cr._mode(job, {}, queue, 1, 1)
        with patch.object(cr, '_devices', side_effect=[['a', 'b'], ['a', 'c']]):
            with self.assertRaisesRegex(ValueError, 'Physical GPU'):
                cr.report(None, None)

    def test_match_before_pooling_count_gpu_seconds_once(self):
        a = [sample(0, 'serial', 100, 0, 20, 50), sample(1, 'overlap', 120, 0, 50, 70)]
        b = [sample(0, 'overlap', 80, 200, 30, 60), sample(1, 'serial', 200, 200, 80, 40)]
        result = cr.compare(a, b)
        self.assertEqual(result['speedup'], 1.5)
        self.assertEqual(result['devices'][0]['speedup'], 1.25)
        self.assertEqual(result['pooled']['serial']['activity']['util_pct'], 42.)
        self.assertEqual(result['pooled']['overlap']['games_per_gpu_hour'], 6912*3600/200)
        for key in ('queue', 'proof', 'mode', 'slot', 'seeds', 'initial'):
            changed = deepcopy(b)
            changed[0][key] = 'other'
            with self.assertRaises(ValueError):
                cr.compare(a, changed)
        b[1]['window']['start'] = 110
        with self.assertRaises(ValueError):
            cr.compare(a, b)
