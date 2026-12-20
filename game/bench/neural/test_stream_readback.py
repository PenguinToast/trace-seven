"""Read streamed continuations without confusing them with the matched trials."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import curve_results
from dual_report import digest
import duplex_evidence
import group_clock
import late_plan
import phase_weight_plan
import queue_stream
import retire_inputs
import retire_rounds
import stream_plan as plan
from test_duplex_evidence import fixture


def stream_fixture(name, slot):
    """Adapt two short synthetic schedules, including an interrupted prefix."""
    data = fixture(slot)
    files, hashes, queue = (data[k] for k in ('files', 'hashes', 'queue'))
    arm, seed = f'lane{slot}', plan.SEEDS[name][slot]
    protocol = replace(duplex_evidence.PROTOCOL, root=group_clock.STREAM, seeds=plan.SEEDS, exe=plan.EXE)
    data.update(seed=seed, protocol=protocol, seeds=plan.SEEDS)
    queue['args'] = ['.neural/'+name]
    queue['parent'] = hashes['scratch.pt'] = plan.PARENTS[name]

    def save(path, raw):
        files[path] = raw
        hashes[path] = digest(raw)
        return hashes[path]

    workloads = {}
    for j in range(2):
        path = f'lane{j}-workload.json'
        workloads[f'{name}-{j}'] = save(path, files[path].replace(b'duplex-a-', (name+'-').encode()))
    trial = json.loads(files['experiment.json'])
    trial.update(parent=queue['parent'], initial=queue['parent'], workloads=workloads, seeds=list(plan.SEEDS[name]))
    save('experiment.json', json.dumps(trial).encode())
    workload = arm+'-workload.json'
    identity, settings = bounded.worker(queue, hashes, arm, seed, protocol=protocol, workload=workload)
    save(arm+'/args.json', json.dumps(settings).encode())
    data['rounds'] = bounded.heads.workload(files[workload], f'{name}-{slot}', protocol, links='current')
    logs = []
    for i, spec in enumerate(data['rounds']):
        stem = f'{arm}/{i:04d}'
        key = stem+'.ready.json'
        row = json.loads(files[key])
        row['identity'] = identity
        row['files']['args.json'] = hashes[arm+'/args.json']
        row['files']['.json'] = save(stem+'.json', json.dumps(spec).encode())
        row['log'][-1].update(effective_entropy=.003, warm_rate=plan.adapter.assignment(seed, arm, hashes[workload]))
        logs.extend(row['log'])
        save(key, json.dumps(row).encode())
    save(arm+'.log', '\n'.join(map(json.dumps, logs)).encode())
    return data, workloads


class StreamReadback(unittest.TestCase):
    def test_independent_lane_admission_rejects_changed_sibling_or_matched_treatment(self):
        for name in plan.SEEDS:
            for slot in (0, 1):
                data, workloads = stream_fixture(name, slot)
                with self.subTest(name=name, slot=slot), patch.object(queue_stream, 'WORKLOADS', workloads):
                    stats, _ = duplex_evidence.verify_lane(**data)
                    self.assertEqual((stats['games'], stats['segments'], stats['epochs']), (1728, 2, 2))
                    with self.assertRaisesRegex(ValueError, 'stream parent'):
                        duplex_evidence.verify_lane(**data, matched=True)
                    with self.assertRaisesRegex(ValueError, 'stream parent'):
                        duplex_evidence.verify_lane(**dict(data, queue=dict(data['queue'], parent='0'*64)))
                    workloads[f'{name}-{1-slot}'] = workloads[f'{name}-{slot}']
                    with self.assertRaisesRegex(ValueError, 'stream parent'):
                        duplex_evidence.verify_lane(**data)

    def test_both_delayed_and_streamed_inputs_bind_only_their_two_original_parents(self):
        for study in (late_plan, plan):
            jobs = phase_weight_plan.jobs(study)
            lanes = [[j['name']] for j in jobs]
            parents = {j['args'][5]: study.PARENTS[j['name']] for j in jobs}
            files = parents | {jobs[0]['outputs'][0]+'/lane0/0000.pt': 'b'*64}
            select = retire_inputs._training_inputs
            self.assertEqual(select(study.TARGET, study.LAUNCH, jobs, lanes, files), parents)
            for key, assignment in (('0'*64, lanes), (study.LAUNCH, lanes[::-1])):
                with self.assertRaisesRegex(ValueError, 'Changed training input'):
                    select(study.TARGET, key, jobs, assignment, files)
            files[jobs[0]['args'][5]] = files[jobs[1]['args'][5]]
            with self.assertRaisesRegex(ValueError, 'Changed training input'):
                select(study.TARGET, study.LAUNCH, jobs, lanes, files)

    def test_activity_and_recovery_select_the_same_early_protocol(self):
        spec = curve_results.study_for(plan.TARGET)
        self.assertEqual(spec, retire_rounds.window_reader(plan.TARGET.name).protocol())
        self.assertEqual(spec.launch, plan.LAUNCH)
        self.assertIn(spec.root, group_clock.EARLY_ROOTS)
        self.assertNotIn(spec.root, group_clock.SHARED_ROOTS)


class SpaceTest(unittest.TestCase):
    def test_scope_excludes_seed_and_incomplete_or_different_lane_inputs(self):
        import stream_space as space
        common = dict(launch=late_plan.LAUNCH, committed=False)
        slots = {k: dict(files=634, bytes=269455208, missing=0) for k in ('0', '1')}
        inputs = dict(common, seed=False, total_bytes=538910416, slots=slots)
        tapes = dict(common, files=480, batches=[{}, {}], total_bytes=178140819)
        space.inventory(dict(inputs=inputs, tapes=tapes))
        for change in (dict(seed=True), dict(launch=plan.LAUNCH), dict(committed=True),
                       dict(slots={'0': slots['0']}), dict(total_bytes=0)):
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                space.inventory(dict(inputs=inputs | change, tapes=tapes))
        with self.assertRaises(RuntimeError):
            space.inventory(dict(inputs=inputs, tapes=dict(tapes, files=479)))


class BlockTest(unittest.TestCase):
    def test_progress_uses_one_overlapping_clock_and_suppresses_restarts(self):
        from stream_curve_results import prefix_totals
        row = dict(segment=10, wall=30, decisions=200, disputes=1, replays=1,
                   primary=400, uploaded=2000, batches=8, indexed=False)
        rows = [row, dict(row, wall=32, primary=300, uploaded=2400, batches=2),
                dict(row, wall=36, indexed=True, uploaded=800)]
        stats = prefix_totals(rows)
        self.assertEqual(stats['games'], 1296)
        self.assertEqual(stats['decisions'], 600)
        self.assertEqual(stats['pace']['games_h'], 129600)
        self.assertEqual(stats['uploads']['stock']['mean_batch'], 70)
        self.assertEqual(stats['uploads']['indexed']['upload_bytes_per_primary'], 2)
        self.assertIsNone(prefix_totals([*rows, dict(row, segment=42)])['pace'])

    def test_matched_exposure_and_pooled_seconds_on_opposite_clocks(self):
        import stock_gate
        from stream_curve_results import protocol, rates
        self.assertEqual(protocol(), curve_results.study_for(plan.TARGET))
        groups = {}
        for slot in (0, 1):
            groups[slot] = []
            for i in range(8, 40, 4):
                indexed = stock_gate.enabled(slot, i)
                seconds = (slot+1)*(8 if indexed else 12)
                groups[slot].append(dict(start=i, indexed=indexed, games=3456, seconds=seconds,
                                         interior_games=2592, interior_s=seconds*.75))
        result = rates(groups)
        self.assertEqual(result['stock']['games'], 27648)
        self.assertEqual(result['indexed']['seconds'], 96)
        self.assertAlmostEqual(result['games_h_ratio'], 1.5)
        self.assertAlmostEqual(result['interior_games_h_ratio'], 1.5)
        for change in (dict(seconds=0), dict(indexed=False), dict(start=9), dict(interior_games=3456)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                rates({0: groups[0], 1: [groups[1][0] | change, *groups[1][1:]]})


if __name__ == '__main__':
    unittest.main()
