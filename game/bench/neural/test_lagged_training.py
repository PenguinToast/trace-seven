"""E392 archive checks using a tiny synthetic legal-length receipt chain."""
from dataclasses import replace
import json
from pathlib import Path, PurePosixPath
import sys
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest
from horizon_spec import HORIZON
from lagged_proof import _roles
from lagged_training import _worker, training
import queue_lagged
from test_lagged_proof import receipt


PROTOCOL = replace(HORIZON, rounds=32, key='rotation', exe='.neural/progress-e385',
                   seeds={name: seed for name, (seed, _) in queue_lagged.PAIRS.items()},
                   arms={'control': {'rival_lag': 0}, 'older': {'rival_lag': 8}})


def fixture(name='rotation-b', protocol=PROTOCOL, driver=queue_lagged):
    seed, order = driver.PAIRS[name]
    corp_only = protocol.key == 'corp-lag'
    args = SimpleNamespace(directory=PurePosixPath('.neural', name), exe=protocol.exe,
                           iterations=32, slots=384, training_seed=seed, smoke=False, order=order)
    queue = dict(args=[str(args.directory), '--'+protocol.key+'-order', order[0]+'-first'], worker=driver.WORKER,
                 torch='2.9.1', parent='f'*64, past='a'*64)
    specs = [dict(seed=f'{name}/{i}/0', games=432, parallel=384, pairs=[[j, j] for j in range(432)])
             for i in range(32)]
    files = {}
    hashes = {k: digest(k.encode()) for k in ('scratch.pt', 'workload.json', 'experiment.json')}
    study = dict(resumed=True, performance={})

    def save(path, data):
        files[path] = json.dumps(data).encode()
        hashes[path] = digest(files[path])

    audit = dict(native_s=1., replayed=[], verified=432, disputed=[], streamed=True,
                 recovery_s=.25, audit_s=.5)
    for arm in order:
        ident, saved = _worker(queue, hashes, arm, seed, protocol)
        ident['args'] = driver.command(args, arm)
        save(arm+'/args.json', saved)
        logs, diagnostics = [], []
        for i, spec in enumerate(specs):
            key = f'{arm}/{i:04d}'
            save(key+'.json', spec)
            hashes[key+'.pt'] = digest(key.encode())
            choices = [[0, 1] for _ in range(432)]
            if corp_only:
                from lagged_credit import rotation
                roles = rotation(432, seed, i)
                for j, role in enumerate(roles):
                    if role == 'runner':
                        choices[j].append(1)
            checked = [dict(deal=j, winner='corp', steps=len(tape)+1, passes=1, digest='d'*64)
                       for j, tape in enumerate(choices)]
            save(key+'.choices.json', choices)
            verify = dict(audit)
            if not i:
                verify.update(replayed=[3, 5], disputed=[5])
                choices[5] = [1, 1]
                save(key+'.disputed.json', choices)
                choices[3] = [0]
                save(key+'.provisional.json', choices)
                save(key+'.disputes.json', {'5': dict(native=dict(i=5, winner='corp', steps=3, forced_passes=1),
                                                       digest='e'*64, referee=dict(deal=5, mismatch=2))})
                for tag, j in (('retry', 3), ('referee', 5)):
                    save(key+'.'+tag+'.json', dict(spec, games=1, parallel=1, ordinals=[j], pairs=[[j, j]]))
            save(key+'.audit.json', dict({k: v for k, v in verify.items() if k != 'verified'}, checked=checked))
            _, graph, update, p, q, timer = receipt(arm, 0, cuda=True)
            version = max(0, i-(8 if arm == 'older' else 0))
            rival = hashes[f'{arm}/{version-1:04d}.pt'] if version else hashes['scratch.pt']
            rot = update['rotation']
            rot.update(roles_sha256=_roles(seed, i, 432), rival_version=version, rival_sha256=rival,
                       all_decisions=864, seats={s: dict(rows=378, seats=378, decisions=378, excluded=54)
                                                 for s in ('corp', 'runner')})
            if corp_only:
                active = [r if r == 'corp' else None for r in roles]
                rot.update(corp_rival_only=True, dispatch_sha256=digest(json.dumps(
                    active, separators=(',', ':')).encode()), all_decisions=918)
                rot['seats']['runner']['excluded'] = 108
            update.update(iteration=i, games=432, decisions=756, forced_passes=432,
                          decisions_per_second=378., corp_wins=432)
            for event in p, q:
                event['ppo'].update(steps=756, choices=756)
                for slot in event['ppo']['padding'].values():
                    slot.update(live=slot['live']*54, allocated=slot['allocated']*54)
            timer.update(games_s=432/7, decisions_s=756/7)
            log = [verify, graph, update, p, q, timer]
            logs.extend(log)
            if not i:
                study['opening'] = dict(decisions=756, all_decisions=864, rows=756,
                    **{k: obj[k] for obj in (rot, update) for k in obj if k.endswith('_sha256')})
                if corp_only:
                    study['opening'].update(all_decisions=918, rival_decisions=54, current_excluded_decisions=108)
            diagnostics.append(dict(iteration=i, **{k: q['ppo'][k] for k in
                                                    ('choices', 'entropy', 'behavior_kl', 'clip_fraction')}))
            committed = {k[len(key):]: h for k, h in hashes.items() if k.startswith(key+'.')}
            if not i:
                for tag in ('.referee.json', '.retry.json'):
                    committed['0000'+tag] = committed.pop(tag)
            committed['args.json'] = hashes[arm+'/args.json']
            save(key+'.ready.json', dict(identity=ident, files=committed, log=log, cpu=[1], cuda=[2],
                 wall_s=8.*(i+1), segment=10. if i < 16 else 5.,
                 shuffle=dict(bit_generator='PCG64', has_uint32=0, uinteger=0, state=dict(state=42, inc=7))))
        files[arm+'.log'] = '\n'.join(map(json.dumps, logs)).encode()
        hashes[arm+'.log'] = digest(files[arm+'.log'])
        study['performance'][arm] = dict(games=432*32, steps=1296*32, decisions=756*32, all_decisions=864*32,
            rows=756*32, peak_MiB=2000, timing_segments=2, epoch2=diagnostics, wall_s=256., iterations_s=224.,
            native_s=32., audit_s=16., recovery_s=8., disputed=1, replayed=2, games_s=432/8, decisions_s=756/8)
        if corp_only:
            study['performance'][arm].update(steps=(3*432+54)*32, all_decisions=918*32)
    return dict(files=files, hashes=hashes, queue=queue, study=study, order=order, specs=specs, seed=seed,
                protocol=protocol)


class LaggedTrainingTest(unittest.TestCase):
    def test_older_first_resumes_and_different_metadata_keep_matched_initial_exposure(self):
        data = fixture()
        runs, clocks, first = training(**data)
        self.assertEqual(tuple(runs), ('older', 'control'))
        self.assertEqual(first['all_behavior'], data['study']['opening']['all_behavior_sha256'])
        self.assertEqual(clocks['older'], {16: 128., 32: 256.})
        self.assertEqual(runs['control']['seconds']['epochs_s'], 64.)
        self.assertEqual((runs['older']['rows'], runs['older']['all_rows']), (756*32, 864*32))
        self.assertEqual(runs['control']['segments'], 2)
        data['study']['resumed'] = False
        with self.assertRaisesRegex(ValueError, 'restart'):
            training(**data)

    def test_reject_cross_arm_lag_and_learner_drift(self):
        data = fixture()
        for i, bad in ((9, 'rival'), (0, 'full'), (1, 'identity')):
            path = f'older/{i:04d}.ready.json'
            original = data['files'][path]
            marker = json.loads(original)
            if bad == 'rival':
                marker['log'][2]['rotation']['rival_sha256'] = data['hashes']['control/0000.pt']
            elif bad == 'full':
                marker['log'][4]['ppo']['steps'] = 864
            else:
                marker['identity']['args'].append('--overlap-credit')
            data['files'][path] = json.dumps(marker).encode()
            with self.subTest(case=bad), self.assertRaises(ValueError):
                training(**data)
            data['files'][path] = original

    def test_reject_rebound_repair_and_opening_rng(self):
        data = fixture()
        key = 'older/0000'
        files, hashes = data['files'], data['hashes']
        marker = json.loads(files[key+'.ready.json'])
        path = key+'.provisional.json'
        before = json.loads(files[path])
        before[2] = [1, 0]
        files[path] = json.dumps(before).encode()
        hashes[path] = marker['files']['.provisional.json'] = digest(files[path])
        files[key+'.ready.json'] = json.dumps(marker).encode()
        with self.assertRaisesRegex(ValueError, 'unrelated'):
            training(**data)
        data = fixture()
        path = 'control/0000.ready.json'
        marker = json.loads(data['files'][path])
        marker['cuda'] = [3]
        data['files'][path] = json.dumps(marker).encode()
        with self.assertRaisesRegex(ValueError, 'matched opening'):
            training(**data)


if __name__ == '__main__':
    unittest.main()
