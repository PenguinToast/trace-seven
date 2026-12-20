"""Four independent E851 streams, simulated terminal archives and CPU AdamW."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_results as previous
import relay_parents as relay
from relay_parents import LANES, canonical, digest
from test_circuit_plan import origins


class RelayParents(unittest.TestCase):
    def setUp(self):
        self.attempt = Path(self.enterContext(TemporaryDirectory()))/'cloud-circuit-e851'/'attempt-test'
        self.attempt.mkdir(parents=True)
        raw = canonical(origins())
        self.course = previous.plan.adapter.Course(raw, digest(raw))
        self.enterContext(patch.object(previous.plan, 'TARGET', self.attempt.parent))
        self.enterContext(patch.object(previous.plan, '_sealed',
                                       return_value=({}, self.course, {'native.py': relay.WORKER})))
        # Synthetic E849 starting hashes need their own compact lineage pins.
        pins = {job: tuple(digest(canonical(relay.lineage(self.course, job, lane))) for lane in LANES)
                for job in relay.ORIGINS}
        self.enterContext(patch.object(relay, 'ORIGINS', pins))
        self.report = dict(games=414720, devices=[])
        self.verify = self.enterContext(patch.object(previous, 'report', return_value=self.report))
        for slot, name in enumerate(previous.SEEDS):
            stats = {}
            for k, lane in enumerate(LANES):
                start = self.course.parents[name][lane]
                stats[lane] = dict(seed=previous.SEEDS[name][k], rate=previous.plan.adapter.rate(name, k),
                                   steps=start['adam_steps']+90001+k, parent=start['checkpoint'],
                                   updates=240, games=103680, epochs=2)
            endings = {lane: digest((name+lane+'-final').encode()) for lane in LANES}
            self.report['devices'].append(dict(slot=slot, job=name, games=207360,
                                               training=stats, endpoints=endings))
            self.archive(slot)
        self.publish()

    def archive(self, slot, lanes=LANES, update=239):
        device = self.report['devices'][slot]
        source = device['job']
        path = self.attempt/(source+'.tar.gz')
        with tarfile.open(path, 'w:gz') as out:
            for lane in lanes:
                member = tarfile.TarInfo(f'.neural/{source}/{lane}/{update:04d}.pt')
                data = (source+lane+'-final').encode()
                member.size = len(data)
                out.addfile(member, BytesIO(data))
        device['archive'] = digest(path.read_bytes())

    def publish(self, status='completed'):
        rows = ['dual plan cloud-circuit-e851 '+relay.LAUNCH, 'attempt '+self.attempt.name]
        rows += [f"{d['job']} {status} 10 480 {d['archive']} terminal" for d in self.report['devices']]
        (self.attempt/'campaign.log').write_text('\n'.join(rows)+'\n')

    def parents(self):
        raw, blobs = relay.seal(self.attempt)
        return relay.decode(raw, digest(raw)), blobs

    def test_final_bytes_and_four_distinct_assignments(self):
        with patch.object(torch, 'load', side_effect=AssertionError('Operator cannot deserialize checkpoints')):
            parents, blobs = self.parents()
        self.verify.assert_called_once_with(self.attempt)
        for device, (job, pair) in zip(self.report['devices'], parents.items(), strict=True):
            for i, lane in enumerate(LANES):
                p = pair[lane]
                self.assertEqual(p['initial'], device['training'][lane]['parent'])
                self.assertEqual(p['adam_steps'], device['training'][lane]['steps'])
                self.assertEqual(p['rate'], device['training'][lane]['rate'])
                self.assertEqual(len(p['origin']), 64)
                self.assertEqual(blobs[job][lane], (p['job']+lane+'-final').encode())
                with self.assertRaisesRegex(ValueError, 'swapped'):
                    relay.admit(p, job, lane, blobs[job][LANES[1-i]])

    def test_reject_provisional_missing_duplicate_or_changed_endpoint(self):
        self.publish('backed up')
        with self.assertRaisesRegex(ValueError, 'terminal receipts'):
            relay.seal(self.attempt)
        self.verify.assert_not_called()
        for lanes, i in [(LANES, 119), (('lane0',), 239), (('lane1', 'lane1', 'lane0'), 239)]:
            self.archive(0, lanes, i)
            self.publish()
            with self.assertRaises(ValueError):
                relay.seal(self.attempt)
        self.archive(0)
        self.publish()
        with (self.attempt/'circuit-a.tar.gz').open('ab') as f:
            f.write(b'unreported change')
        with self.assertRaisesRegex(ValueError, 'Changed E851 archive'):
            relay.seal(self.attempt)

    def test_report_must_match_each_original_lane(self):
        lane = self.report['devices'][1]['training']['lane0']
        for change in [dict(updates=239), dict(rate=3e-6), dict(seed=1423), dict(parent='0'*64), dict(epochs=1)]:
            with self.subTest(change=change), patch.dict(lane, change), self.assertRaisesRegex(ValueError, 'lane'):
                relay.seal(self.attempt)

    def test_reject_changed_lineage_even_with_new_manifest_digest(self):
        raw, _ = relay.seal(self.attempt)
        with self.assertRaises(ValueError):
            relay.decode(raw, digest(b'wrong'))
        pair = json.loads(raw)['parents']['relay-a']
        other = pair['lane1']
        for change in [dict(rate=6e-6), dict(initial=other['initial']), dict(origin=other['origin']),
                       dict(checkpoint=other['checkpoint']), dict(archive='0'*64), dict(adam_steps=480),
                       dict(workload=other['workload']), dict(lane=1), dict(job='circuit-b')]:
            doc = json.loads(raw)
            doc['parents']['relay-a']['lane0'].update(change)
            changed = canonical(doc)
            with self.subTest(change=change), self.assertRaises(ValueError):
                relay.decode(changed, digest(changed))

    def fixture(self, job, lane):
        parents, _ = self.parents()
        parent = parents[job][lane]
        source = parent['job']
        original = self.course.assignment(parent['seed'], lane, parent['workload'])
        old_path = (f'.neural/{source}/scratch.pt' if lane == 'lane0'
                    else f'.neural/study/{source}/lane1.pt')
        new_path = old_path.replace(source, job)
        # Exercise both possible rate transitions, including fast to ordinary.
        rate = relay.BASE if parent['rate'] != relay.BASE else 2*relay.BASE
        record = dict(parent=parent, rate=rate, seed=1433)
        args = SimpleNamespace(output=Path('.neural')/job/lane, checkpoint=Path(new_path),
                               lr=rate, seed=record['seed'], device='cuda', iterations=240)
        model = torch.nn.Linear(3, 2)
        model.spec, model.config = dict(version=2), {}
        opt = torch.optim.AdamW(model.parameters(), lr=rate)
        saved = torch.optim.AdamW(model.parameters(), lr=parent['rate']).state_dict()
        for k, p in enumerate(model.parameters()):
            saved['state'][k] = dict(step=torch.tensor(float(parent['adam_steps'])),
                                     exp_avg=torch.full_like(p, .3+k), exp_avg_sq=torch.full_like(p, .05+k))
        meta = dict(source=old_path, teacher_free=True, warm_rate=original, profile=relay.PROFILE,
                    games=103680, catalogue_padding=True, ppo_no_prefill=True)
        state = dict(step=480, metadata=meta, model=model.state_dict(), optimizer=saved,
                     schema=model.spec, config=model.config)
        return model, opt, state, args, record

    def test_windows_and_linux_source_paths_restore_every_moment_and_age(self):
        for job in relay.ORIGINS:
            for lane in LANES:
                model, opt, state, args, record = self.fixture(job, lane)
                if job == 'relay-a':
                    state['metadata']['source'] = state['metadata']['source'].replace('/', '\\')
                original = deepcopy(state['optimizer'])
                relay.restore(model, opt, state, args, record)
                self.assertEqual(opt.param_groups[0]['lr'], args.lr)
                self.assertEqual(state['optimizer']['param_groups'], original['param_groups'])
                torch.testing.assert_close(opt.state_dict()['state'], original['state'], atol=0, rtol=0)

    def test_reject_wrong_source_reset_or_incomplete_adam(self):
        model, opt, state, args, record = self.fixture('relay-a', 'lane1')
        for key in ('source', 'lineage', 'teacher', 'rate', 'steps', 'missing', 'order', 'moment', 'games'):
            bad = deepcopy(state)
            slots, group = bad['optimizer']['state'], bad['optimizer']['param_groups'][0]
            if key == 'source':
                bad['metadata']['source'] = '.neural/circuit-a/scratch.pt'
            elif key == 'lineage':
                bad['metadata']['warm_rate']['parent']['seed'] += 1
            elif key == 'teacher':
                bad['metadata']['teacher_free'] = False
            elif key == 'rate':
                group['lr'] = args.lr
            elif key == 'steps':
                slots[1]['step'] -= 1
            elif key == 'missing':
                del slots[0]
            elif key == 'order':
                group['params'].reverse()
            elif key == 'moment':
                slots[0]['exp_avg'].fill_(float('nan'))
            else:
                bad['metadata']['games'] -= 432
            with self.subTest(key=key), self.assertRaises(ValueError):
                relay.restore(model, opt, bad, args, record)
            self.assertFalse(opt.state)

    def test_restart_does_not_overwrite_queue_moments(self):
        model, opt, state, args, record = self.fixture('relay-b', 'lane1')
        state.update(step=12)
        state['metadata'].update(games=2592, warm_rate=record, source=str(args.checkpoint))
        state['optimizer']['param_groups'][0]['lr'] = args.lr
        relay.restore(model, opt, state, args, record)
        self.assertFalse(opt.state)
        with self.assertRaisesRegex(ValueError, 'restart'):
            relay.restore(model, opt, state, args, dict(record, seed=1433, workload='unexpected'))


if __name__ == '__main__':
    unittest.main()
