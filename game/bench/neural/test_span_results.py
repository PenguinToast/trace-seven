"""Long, independently seeded receipt streams with no external model loading."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import duplex_evidence
import duplex_worker
from scorecard import FINAL, load
import span_plan as plan
import span_results as results
from span_results import canonical, digest
from test_duplex_evidence import fixture
from test_scorecard import fixtures


def child(study=results.SPAN, spec=None):
    """A full sparse second lane. A retry and a dispute precede a restart."""
    data = fixture(1, recovery=True)
    job, lane, spec = tuple(study.seeds)[1], 'lane1', spec or results.protocol()
    seed = spec.seeds[job][1]
    files, hashes, queue, perf = (data[k] for k in ('files', 'hashes', 'queue', 'perf'))
    parent = study.parents.PARENTS[job]['checkpoint']
    queue.update(args=['.neural/'+job, '--window-curve', '240'], parent=parent)
    hashes['scratch.pt'] = parent

    def save(k, doc):
        files[k] = json.dumps(doc).encode()
        hashes[k] = digest(files[k])

    workload = lane+'-workload.json'
    raw = json.loads(files[workload])['rounds'][0]
    for j in range(2):
        save(f'lane{j}-workload.json', dict(rounds=[dict(raw, seed=f'{job}-{j}/{i}/0') for i in range(240)]))
    save('experiment.json', dict(parent=parent, initial=parent, profile='v9-pass', teacher_free=True,
                                 simultaneous=True, seeds=spec.seeds[job],
                                 workloads={f'{job}-{j}': hashes[f'lane{j}-workload.json'] for j in range(2)}))
    rounds = results.heads.workload(files[workload], job+'-1', spec, links='current')
    identity, settings = bounded.worker(queue, hashes, lane, seed, protocol=spec, workload=workload)
    save(lane+'/args.json', settings)
    record = study.rate.assignment(seed, lane, hashes[workload])
    logs, omitted = [], {f'lane0/{i:04d}.pt': digest(str(i).encode()) for i in range(240) if i not in (119, 239)}
    for i, r in enumerate(rounds):
        key = f'{lane}/{i:04d}'
        if i >= 4:
            for suffix in ('.audit.json', '.choices.json', '.ready.json'):
                files[key+suffix] = files[lane+'/0003'+suffix]
                hashes[key+suffix] = hashes[lane+'/0003'+suffix]
        ready = json.loads(files[key+'.ready.json'])
        ready.update(identity=identity, wall_s=11.*(i+1))
        save(key+'.json', r)
        ready['files']['.json'] = hashes[key+'.json']
        ready['files']['args.json'] = hashes[lane+'/args.json']
        ready['files']['.pt'] = hashes[key+'.pt'] = digest(key.encode())
        if i not in (119, 239):
            omitted[key+'.pt'] = hashes.pop(key+'.pt')
        if not i:
            for suffix in ('.retry.json', '.referee.json'):
                save(key+suffix, dict(json.loads(files[key+suffix]), seed=r['seed']))
                ready['files']['0000'+suffix] = hashes[key+suffix]
        ready['log'][2]['iteration'] = i
        ready['log'][-1].update(warm_rate=record)
        logs.extend(ready['log'])
        save(key+'.ready.json', ready)
    files[lane+'.log'] = b'\n'.join(json.dumps(r).encode() for r in logs)
    for field in ('games', 'decisions', 'steps', 'wall_s', 'iterations_s', 'native_s', 'recovery_s', 'audit_s'):
        perf[field] *= 60
    perf['epoch2'] = [dict(perf['epoch2'][0], iteration=i) for i in range(240)]
    return dict(data, rounds=rounds, seed=seed, protocol=spec, seeds=spec.seeds, omitted=omitted)


def evidence(slot, plan=plan, study=results.SPAN):
    job = plan.jobs()[slot]
    name = job['name']
    files, hashes = {}, {'scratch.pt': plan.PARENTS[name]}
    manifest = dict(version=2, rounds=240, mid=120, count=480, terminal=True, job_sha256=digest(canonical(job)),
                    initial=hashes['scratch.pt'], markers={}, omitted={})
    for j, lane in enumerate(results.base.LANES):
        files[lane+'-workload.json'] = (name+lane).encode()
        rate = study.rate.assignment(plan.SEEDS[name][j], lane, digest(files[lane+'-workload.json']))
        timer = dict(warm_rate=rate, effective_lr=3e-6, ordered_ppo=dict(passes=[dict(backward=2), dict(backward=3)]))
        for i in range(240):
            stem = f'{lane}/{i:04d}'
            sha = digest((name+stem).encode())
            marker = stem+'.ready.json'
            files[marker] = canonical(dict(log=[dict(iteration=i), timer], files={'.pt': sha}))
            manifest['markers'][stem] = hashes[marker] = digest(files[marker])
            if i in (119, 239):
                hashes[stem+'.pt'] = sha
            else:
                manifest['omitted'][stem+'.pt'] = sha
    files['window.json'] = canonical(manifest)
    hashes['window.json'] = digest(files['window.json'])
    return job, files, hashes, manifest


def panels():
    def panel(loss):
        rows = list(fixtures(144, FINAL, transfer_loss=loss))
        for row in rows:
            c, r = divmod(row['index'], 12)
            row['outcome'].update(corp=f'c{c}', runner=f'r{r}', lists=[f'{c:016x}', f'{24+r:016x}'],
                                  schedule=[f'dev-corp-{c+1}-a', f'dev-runner-{r+1}-a'])
        return load(rows, 0, 144, False)[:2]

    weak, good = panel(True), panel(False)
    scores = {'direct': weak, 'lane0-120': weak, 'lane1-120': good, 'lane0-240': good, 'lane1-240': weak}
    gain, loss, same = (list(results.heads.compare(*pair)) for pair in ((weak, good), (good, weak), (weak, weak)))
    return scores, {'120': dict(lane0=same, lane1=gain), '240': dict(lane0=gain, lane1=same),
                    '120_to_240': dict(lane0=gain, lane1=loss)}


class SpanResults(unittest.TestCase):
    def test_full_coordinator_wall_and_panel_order(self):
        info = dict(starts=[0, 0], rounds=240, serial=False, start=100., unix_start=1000.)
        files, runs, children = {}, {}, []
        for slot, lane in enumerate(results.base.LANES):
            events = []
            for i in range(240):
                index = i*2+slot
                t = 103. + index*10
                events.extend(dict(event=phase, index=index, clock=t+dt, reserved=1 << 30, wait_s=0.)
                              for phase, dt in zip(duplex_worker.PHASES, [0, 8, 9, 17], strict=True))
                timer = dict(total_s=15., rollout_s=8., credit_s=.5, staging_s=1.5, epochs_s=[2., 2.], save_s=1.)
                wall = t+16-info['start']
                files[f'{lane}/{i:04d}.ready.json'] = canonical(dict(segment=100., wall_s=wall, log=[timer]))
            runs[lane] = dict(games=103680, updates=240, epochs=2, decisions=180000, segments=1, wall_s=wall)
            children.append(dict(events=events, spawn=101., finished=t+18))
        clock = duplex_worker._timing(info, children, 4915., 5815.)
        names = ('direct', 'lane0-240', 'lane1-240', 'lane0-120', 'lane1-120')
        study = dict(clock=clock, resumed=False, panels=[
            dict(name=k, start=4916+i, end=4917+i, unix_start=5816+i, unix_end=5817+i)
            for i, k in enumerate(names)])
        totals = results.base.timing(study, files, runs, ages=(120, 240))
        self.assertEqual((totals['games'], totals['seconds'], totals['through_panels_s']), (207360, 4815, 4821))
        with self.assertRaisesRegex(ValueError, 'incomplete'):
            results.base.timing(study, files, runs)
        study['panels'][1]['name'] = 'lane0-40'
        with self.assertRaisesRegex(ValueError, 'panel order'):
            results.base.timing(study, files, runs, ages=(120, 240))

    def test_independent_schedules_and_two_pass_recovery(self):
        self.assertEqual(results.base.study_for(plan.TARGET), results.protocol())
        with patch.dict(plan.WORKLOADS, {'span-a-1': plan.WORKLOADS['span-a-0']}), self.assertRaises(ValueError):
            results.protocol()
        data = child()
        stats, _ = duplex_evidence.verify_lane(**data)
        self.assertEqual((stats['games'], stats['updates'], stats['epochs']), (103680, 240, 2))
        self.assertEqual((stats['replayed'], stats['disputed'], stats['segments']), (2, 1, 2))
        for change in (dict(matched=True), dict(seed=787)):
            with self.assertRaises(ValueError):
                duplex_evidence.verify_lane(**dict(data, **change))
        data['hashes']['scratch.pt'] = plan.PARENTS['span-a']
        with self.assertRaisesRegex(ValueError, 'parent'):
            duplex_evidence.verify_lane(**data)

    def test_early_retired_update_still_bound_to_manifest_and_rate(self):
        job, files, hashes, manifest = evidence(0)
        self.assertEqual(len(results.commitments(job, files, hashes, manifest)), 476)
        with self.assertRaisesRegex(ValueError, 'checkpoint'):
            results.commitments(job, files, dict(hashes, **{'lane0/0039.pt': digest(b'old')}), manifest)
        marker = 'lane0/0039.ready.json'
        row = json.loads(files[marker])
        row['log'][-1]['warm_rate']['parent']['adam_steps'] += 1
        files[marker] = canonical(row)
        hashes[marker] = digest(files[marker])
        with self.assertRaisesRegex(ValueError, 'commitment'):
            results.commitments(job, files, hashes, manifest)
        with self.assertRaisesRegex(ValueError, 'assignment'):
            results.detail(files, {}, name=job['name'])
        hashes['lane0/0119.pt'] = digest(b'changed')
        with self.assertRaisesRegex(ValueError, 'scored checkpoint'):
            results.commitments(job, files, hashes, manifest)

    def test_parent_and_midpoint_contrasts_and_restarted_clocks(self):
        self.compare_family(plan, results.SPAN)

    def test_range_requires_new_registration_order_and_correct_e542_parent_lane(self):
        import range_plan
        import range_results
        study = range_results.RANGE
        spec = results.base.study_for(range_plan.TARGET)
        self.assertEqual((spec.root, spec.rounds, spec.seeds), (study.root, 240, study.seeds))
        with patch.object(range_plan, 'REGISTRATIONS', results.REGISTRATIONS), self.assertRaises(ValueError):
            range_results.protocol()
        with patch.dict(study.parents.PARENTS['range-b'], lane=0), self.assertRaisesRegex(ValueError, 'A0'):
            range_results.protocol()
        data = child(study, spec)
        stats, _ = duplex_evidence.verify_lane(**data)
        self.assertEqual((stats['games'], stats['updates'], stats['epochs']), (103680, 240, 2))
        self.assertEqual((stats['replayed'], stats['disputed'], stats['segments']), (2, 1, 2))
        with self.assertRaisesRegex(ValueError, 'parent'):
            duplex_evidence.verify_lane(**dict(data, protocol=results.protocol()))
        data['hashes']['scratch.pt'] = plan.PARENTS['span-b']
        with self.assertRaisesRegex(ValueError, 'parent'):
            duplex_evidence.verify_lane(**data)
        self.compare_family(range_plan, study)

    def test_range_terminal_proof_cannot_cross_studies(self):
        import cloud_queue
        import range_plan
        import range_results
        job, files, hashes, manifest = evidence(0, range_plan, range_results.RANGE)
        reader = results.base.window_reader(job['name'])
        self.assertIs(reader, range_results)
        validator = cloud_queue.window_validator(job)
        self.assertEqual(validator.NAMES, tuple(range_results.SEEDS))
        with patch.object(validator, 'validate', return_value=manifest) as verify:
            self.assertEqual(reader.terminal('archive', job, files, hashes), manifest['omitted'])
            verify.assert_called_once_with('archive', job, terminal=True)
        with self.assertRaisesRegex(ValueError, 'checkpoint'):
            results.commitments(job, files, hashes, manifest)
        with self.assertRaisesRegex(ValueError, 'range archive'):
            reader.terminal('archive', plan.jobs()[0], files, hashes)

    def compare_family(self, plan, study):
        scores, changes = panels()
        devices = []
        for i, (name, seeds) in enumerate(study.seeds.items()):
            job, files, hashes, manifest = evidence(i, plan, study)
            rows = results.base.compare(scores, changes, seeds, ages=(120, 240))
            detail = results.detail(files, scores, name=name, study=study)
            self.assertEqual(detail['training']['lane1']['adam_steps']['120'], detail['parent']['adam_steps']+600)
            families = detail['training']['lane0']['families']['corp']
            self.assertEqual(families['medium+guarded']['own']['improved'], 12)
            self.assertEqual(families['hard']['opposing']['tied'], 12)
            devices.append(dict(slot=i, job=name, seeds=seeds, initial=hashes['scratch.pt'], rows=rows,
                controls={k: name+k for k in FINAL}, detail=detail, resumed=False,
                totals=dict(games=207360, seconds=7200, through_panels_s=7500),
                openings={lane: dict.fromkeys(('rollout', 'actions', 'behavior'), name+lane)
                          for lane in results.base.LANES},
                training={lane: dict(games=103680, decisions=10**6) for lane in results.base.LANES},
                coverage={lane: dict(backward=1200) for lane in results.base.LANES},
                window=dict(measured={k: h for k, h in hashes.items() if k.endswith('.pt')},
                            omitted_commitments=manifest['omitted'])))
        result = results.summarize(devices, study=study)
        self.assertIn(study.origin, result['note'])
        self.assertEqual(result['pooled']['games_per_gpu_hour'], 103680)
        self.assertEqual(len(result['summary']), 12)
        medium = next(x for x in result['summary'] if x['opponent'] == 'medium')
        self.assertEqual([medium[k] for k in ('games', 'hard_control', 'direct', 'at120', 'at240', 'late_pp')],
                         [576, 288, 0, 192, 192, 0])
        for i, change in enumerate(medium['by_seed_pp']):
            self.assertAlmostEqual(change, (-1)**i * 200/3)
        devices[0].update(resumed=True, totals=None)
        self.assertIsNone(results.summarize(devices, study=study)['pooled'])
        devices[0]['openings']['lane1'] = devices[1]['openings']['lane0']
        with self.assertRaisesRegex(ValueError, 'reused stream'):
            results.summarize(devices, study=study)
        changes['120_to_240']['lane1'] = changes['240']['lane1']
        with self.assertRaisesRegex(ValueError, 'contrast'):
            results.base.compare(scores, changes, seeds, ages=(120, 240))


if __name__ == '__main__':
    unittest.main()
