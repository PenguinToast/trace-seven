"""CPU-only E541 evidence checks, including masked PPO after a repaired deal."""
from dataclasses import replace
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bounded_replicates as bounded
import duplex_evidence
from lagged_proof import _roles
import peer_league as league
import peer_results as results
from test_tail_results import pair
from test_warm_results import child as warm_child


def rotation(seed, lane, i, games):
    seat = dict(seats=7*games//8, rows=7*games//8, decisions=7*games//8, excluded=games//8)
    return dict(league.assignment(seed, lane, i), roles_sha256=_roles(league.ROLE_SEED, i, games),
                all_behavior_sha256='e'*64, all_decisions=2*games, seats=dict(corp=seat, runner=seat))


def child(slot, *, name='peer-a'):
    """Two observations per game. Omit one in each game with a frozen rival."""
    case = warm_child(slot)
    group = 'ab' if name[-1] in 'ab' else 'cd'
    protocol = replace(results.protocol(group), rounds=4)
    files, hashes, queue, perf = (case[k] for k in ('files', 'hashes', 'queue', 'perf'))
    lane, seed = f'lane{slot}', protocol.seeds[name][slot]
    queue['args'] = ['.neural/'+name]

    def save(key, doc):
        files[key] = json.dumps(doc).encode()
        hashes[key] = results.digest(files[key])

    workload = lane+'-workload.json'
    specs = json.loads(files[workload])
    for i, spec in enumerate(specs['rounds']):
        spec['seed'] = f'{name}-0/{i}/0'
    for k in results.base.LANES:
        save(k+'-workload.json', specs)
    save('experiment.json', dict(initial=league.PARENT, parent=league.PARENT, profile='v9-pass',
                                 teacher_free=True, simultaneous=True, seeds=[seed, seed],
                                 workloads={f'{name}-{j}': hashes[workload] for j in range(2)}))
    rounds = results.heads.workload(files[workload], name+'-0', protocol, links='current')
    identity, settings = bounded.worker(queue, hashes, lane, seed, protocol=protocol, workload=workload)
    save(lane+'/args.json', settings)
    logs = []
    for i, spec in enumerate(rounds):
        key = f'{lane}/{i:04d}'
        marker = json.loads(files[key+'.ready.json'])
        marker['identity'] = identity
        save(key+'.json', spec)
        marker['files'].update({'.json': hashes[key+'.json'], 'args.json': hashes[lane+'/args.json']})
        if not i:
            for suffix in ('.retry.json', '.referee.json'):
                save(key+suffix, dict(json.loads(files[key+suffix]), seed=spec['seed']))
                marker['files']['0000'+suffix] = hashes[key+suffix]
        update, a, b, timer = marker['log'][-4:]
        update.update(rotation=rotation(seed, lane, i, 432), decisions=756, decisions_per_second=189.)
        padding = {k: dict(live=n, allocated=n*16, multiple=16.) for k, n in
                   (('steps', 756), ('board', 7560), ('actions', 1512))}
        for epoch in (a, b):
            epoch['ppo'].update(steps=756, choices=756, padding=padding)
        counts = dict(forward=12, backward=12, board=120960, actions=24192)
        timer.update(decisions_s=75.6, effective_lr=3e-6, warm_rate=results.assignment(seed, lane, hashes[workload]),
                     ordered_ppo=dict(observations=756, peaks=[1, 1], maxima=[10, 2],
                                      fallback='none', passes=[counts, counts]))
        perf['epoch2'][i]['choices'] = 756
        logs.extend(marker['log'])
        save(key+'.ready.json', marker)
    files[lane+'.log'] = b'\n'.join(json.dumps(r).encode() for r in logs)
    hashes[lane+'.log'] = results.digest(files[lane+'.log'])
    perf.update(decisions=3024, decisions_s=3024/44)
    return dict(case, rounds=rounds, seed=seed, protocol=protocol, seeds=protocol.seeds)


def device(name, seed):
    files, panels = pair(league.SEEDS.index(seed) % 2)
    panels['direct'] = panels[f'lane{league.SEEDS.index(seed) % 2}-16']
    for lane in results.base.LANES:
        for i in range(40):
            update = dict(rotation=rotation(seed, lane, i, 432))
            timer = dict(ordered_ppo=dict(passes=[dict(backward=4)]*2))
            files[f'{lane}/{i:04d}.ready.json'] = json.dumps(dict(log=[update, {}, {}, timer]))
    lanes = results.base.LANES
    return dict(job=name, seeds=(seed, seed), initial=league.PARENT, resumed=False,
                controls={k: name+k for k in results.FINAL}, detail=results.detail(files, panels, seed=seed),
                openings={k: dict.fromkeys(('rollout', 'actions', 'behavior'), name) for k in lanes},
                midpoints={k: name+k+'16' for k in lanes}, endpoints={k: name+k+'40' for k in lanes},
                training={k: dict(decisions=30240, games=17280) for k in lanes},
                totals=dict(games=34560, seconds=1800))


class PeerResultsTest(unittest.TestCase):
    def test_restored_arms_bind_the_unmasked_repair_and_each_masked_pass(self):
        for group, name in [('ab', 'peer-a'), ('cd', 'peer-d')]:
            spec = results.protocol(group)
            self.assertEqual(results.base.study_for(Path(spec.root)), spec)
            openings = []
            for slot in range(2):
                data = child(slot, name=name)
                stats, opening = duplex_evidence.verify_lane(**data)
                self.assertEqual((stats['segments'], stats['replayed'], stats['disputed']), (2, 2, 1))
                self.assertEqual((stats['decisions'], opening['decisions'], len(opening['checked'])), (3024, 756, 432))
                self.assertNotEqual(opening['all_behavior'], opening['behavior'])
                openings.append(opening)
            self.assertEqual(*openings)

    def test_reject_impossible_exclusions_and_altered_ancestry(self):
        data = child(1)
        files = data['files']
        key = 'lane1/0002.ready.json'
        original = files[key]
        for change in (lambda log: log[-1]['warm_rate']['parent'].update(adam_steps=15113),
                       lambda log: log[-3]['ppo'].update(steps=864),
                       lambda log: log[-4]['rotation'].update(peer=0),
                       lambda log: log[-4]['rotation'].update(all_behavior_sha256='b'*64)):
            marker = json.loads(original)
            change(marker['log'])
            files[key] = json.dumps(marker)
            with self.assertRaises(ValueError):
                duplex_evidence.verify_lane(**data)
        marker = json.loads(original)
        checked = json.loads(files['lane1/0002.audit.json'])['checked']
        checked[0]['steps'] -= 1
        with self.assertRaisesRegex(ValueError, 'complete rollout'):
            results.checked_peer(marker, 743, 'lane1', 2, checked, 863, games=432)

    def test_only_four_seeds_balance_exposure_and_reverse_lane_order(self):
        devices = [device(name, seed) for name, seed in zip(league.NAMES, league.SEEDS, strict=True)]
        self.assertFalse(results.summarize(devices[:2], ('ab',))['balanced'])
        joint = results.summarize(devices, ('ab', 'cd'))
        self.assertTrue(joint['balanced'])
        self.assertEqual(joint['games_per_arm']['40'], 69120)
        self.assertEqual(joint['pooled']['games'], 138240)
        self.assertEqual(joint['pooled']['excluded_decisions'], 8*40*108)
        self.assertEqual(len(joint['summary']), 24)
        for row in joint['summary']:
            for key, progress in row['progress'].items():
                gain = 100*(row[key]-row['parent'])/row['games']
                self.assertAlmostEqual(progress['pp_per_10k_games'], gain*10000/(432*row['update']))
                self.assertEqual(progress['pp_per_paired_gpu_hour'], 2*gain if row['update']==40 else None)
        for d in devices:
            self.assertEqual(devices[0]['detail']['rows'], d['detail']['rows'])
            self.assertEqual(d['detail']['training']['fixed']['adam_steps']['40'], 15432)
        devices[1]['resumed'] = True
        resumed = results.summarize(devices, ('ab', 'cd'))
        self.assertIsNone(resumed['pooled'])
        self.assertTrue(all(r['progress']['fixed']['pp_per_paired_gpu_hour'] is None for r in resumed['summary']))
        devices[-1]['detail']['training']['rotating']['peers'][20] = 2
        with self.assertRaisesRegex(ValueError, 'schedule'):
            results.summarize(devices, ('ab', 'cd'))


if __name__ == '__main__':
    unittest.main()
