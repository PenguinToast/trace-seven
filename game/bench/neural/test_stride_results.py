"""E901. Synthetic terminal evidence exercises the deployed gate and block scorer."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_activity
from stride_referee import projection
import stride_results as results


def terminal(job, device, *, resumed=False):
    runs = [dict(slot=k, start_iteration=int(resumed), end_iteration=240, events=[]) for k in range(2)]
    clock = dict(runs=runs, unix_start=1000.+device, start=0.)
    files, decisions, t = {}, [], 0.
    tape = json.dumps([[0]]*432).encode()
    for j in range(480):
        i, slot = divmod(j, 2)
        lane = f'lane{slot}'
        seed = f'{job}-{slot}/{i}/0'
        direct = projection(seed)
        t += (4 if direct else 5) + j%3
        runs[slot]['events'].append(dict(event='saved', index=j, clock=t))
        n = 100+j%30
        decisions.append(n)
        fallback = j in (0, 479)
        audit = dict(replayed=[0] if fallback else [], verified=432, streamed=True)
        update = dict(iteration=i, games=432, decisions=n, teacher_free=True)
        epoch = dict(ppo=dict(choices=n))
        stats = dict(frames=2, rows=432, cold=0, dynamic=0, indexed=432, indexed_bytes=432, upload_bytes=432)
        arena = dict(games=432, batches=2, neural_steps=432, upload_bytes=432)
        upload = dict(job=job, lane=lane, iteration=i, indexed=True, primary=stats, arena=arena)
        marker = dict(upload=upload, completed=None, log=[audit, update, epoch, epoch, {}],
                      stage=dict(carry=True, fallback=fallback, frames=2, rows=432),
                      referee=dict(seed=seed, direct=direct, workers=12))
        key = f'{lane}/{i:04d}'
        files[key+'.ready.json'] = json.dumps(marker).encode()
        files[key+'.choices.json'] = tape
    files['study.json'] = json.dumps(dict(clock=clock, resumed=resumed)).encode()
    return files, circuit_activity._blocks(clock, device, decisions)


def trial(job, files):
    return results.prior._trial(results.worker.CROSSOVER, job, files, json.loads(files['study.json']), True)


class StrideResults(unittest.TestCase):
    def test_relay_scores_unchanged_without_reopening_the_tapes(self):
        import completed_gate
        import relay_results as relay
        devices, groups = [], []
        for device, job in enumerate(relay.SEEDS):
            files, _ = terminal('stride-'+job[-1], device)
            for j in range(480):
                i, slot = divmod(j, 2)
                key = f'lane{slot}/{i:04d}.ready.json'
                row = json.loads(files[key])
                row['upload']['job'] = job
                row.pop('referee')
                if completed_gate.overlap(device, i):
                    fallback = row['stage']['fallback']
                    row['completed'] = dict(library=completed_gate.PIN, submitted=432-int(fallback),
                                            ready=420, joined=not fallback)
                files[key] = json.dumps(row).encode()
            gate = relay.worker.CROSSOVER
            study = json.loads(files['study.json'])
            # The original reader reopened just the marker files after checking tapes.
            old = {2*i+slot: gate.verify_marker(json.loads(files[f'lane{slot}/{i:04d}.ready.json']),
                                               job, f'lane{slot}', i)
                   for i in range(240) for slot in range(2)}
            groups.append(gate.score_blocks(job, files, study['clock'], old))
            _, blocks = relay.prior._trial(gate, job, files, study, True)
            self.assertEqual(blocks, groups[-1])
            devices.append(dict(job=job, blocks=blocks))
            files['lane1/0239.choices.json'] = b'[]'
            with self.assertRaisesRegex(ValueError, 'Wrong primary tape'):
                relay.prior._trial(gate, job, files, study, True)
        with patch.object(relay, '_checked', return_value=dict(devices=devices, pooled={})), \
                patch.object(circuit_activity, '_markers', side_effect=AssertionError('Second scan')):
            report = relay.report(Path('synthetic'))
        self.assertEqual(report['packing'], relay.compare(groups))
        for device, group in zip(devices, groups, strict=True):
            self.assertEqual(device['packing'], relay.compare([group]))
            self.assertNotIn('blocks', device)
        interrupted = dict(pooled=None, devices=[dict(blocks=None), dict(blocks=groups[0])])
        with patch.object(relay, '_checked', return_value=interrupted):
            report = relay.report(Path('synthetic'))
        self.assertIsNone(report['packing'])
        self.assertEqual(report['devices'], [{}, {}])

    def test_real_gate_scores_the_same_complete_saves_and_interiors(self):
        groups, devices = [], []
        for device, job in enumerate(results.SEEDS):
            files, expected = terminal(job, device)
            evidence, blocks = trial(job, files)
            self.assertEqual(set(evidence), set(range(480)))
            self.assertEqual(evidence[0]['referee']['seed'], f'{job}-0/0/0')
            self.assertEqual(evidence[479]['referee']['seed'], f'{job}-1/239/0')
            self.assertEqual(sum(b['repairs'] for b in blocks), 1)  # Exclude warmup.
            for block, original in zip(blocks, expected, strict=True):
                fields = dict(block)
                fields['large'] = fields.pop('direct')
                fields.pop('repairs')
                self.assertEqual(fields, original)
            groups.append(expected)
            devices.append(dict(job=job, blocks=blocks))
        expected = circuit_activity._contrast(groups)
        with patch.object(results, '_checked', return_value=dict(devices=devices, pooled={})):
            result = results.report(Path('synthetic'))
        score = result['referee']
        for mode, old in [('ordinary', 'standard'), ('direct', 'large')]:
            self.assertEqual(score[mode], dict(expected[old], repaired_updates=1))
        self.assertEqual(score['direct_faster_pairs'], 14)
        for k in expected.keys()-{'standard', 'large', 'large_faster_pairs'}:
            self.assertEqual(score[k], expected[k])
        for device in result['devices']:
            self.assertNotIn('blocks', device)
            self.assertEqual(device['referee']['direct']['games'], 14*16*432)

    def test_restart_still_checks_first_and_last_verdict_without_comparing_clocks(self):
        job = 'stride-a'
        files, _ = terminal(job, 0, resumed=True)
        _, blocks = trial(job, files)
        self.assertIsNone(blocks)
        for key in ('lane0/0000.ready.json', 'lane1/0239.ready.json'):
            bad = json.loads(files[key])
            bad['referee']['direct'] = not bad['referee']['direct']
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'verifier assignment'):
                trial(job, files | {key: json.dumps(bad).encode()})
        checked = dict(pooled=None, devices=[dict(blocks=None), dict(blocks=[{}])])
        with patch.object(results, '_checked', return_value=checked):
            result = results.report(Path('synthetic'))
        self.assertIsNone(result['referee'])
        self.assertTrue(all('referee' not in d for d in result['devices']))


if __name__ == '__main__':
    unittest.main()
