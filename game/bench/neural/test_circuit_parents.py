"""E851 handoff. Synthetic E849 terminal archives and CPU AdamW slots."""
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
import circuit_parents as handoff
from circuit_parents import digest
import frontier_results as frontier


class CircuitParents(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        target = Path(temp.name)/'cloud-frontier-e849'
        self.attempt = target/'attempt-example'
        self.attempt.mkdir(parents=True)
        self.startPatch(patch.object(frontier.plan, 'TARGET', target))
        self.result = dict(devices=[])
        self.verify = self.startPatch(patch.object(frontier, 'report', return_value=self.result))
        for slot, (name, seeds) in enumerate(frontier.plan.SEEDS.items()):
            initial = frontier.plan.PARENTS[name]
            fits = {}
            pins = {}
            for j, lane in enumerate(handoff.LANES):
                age = frontier.plan.adapter.PARENTS[name]['adam_steps']
                fits[lane] = dict(seed=seeds[j], lane=lane,
                                  adam_steps={'0': age, '16': age+6000, '40': age+15000+j})
                pins[lane] = digest((name+lane).encode())
            self.result['devices'].append(dict(job=name, slot=slot, initial=initial, seeds=seeds, endpoints=pins,
                                               detail=dict(training=fits),
                                               window=dict(measured={k+'/0039.pt': v for k, v in pins.items()})))
            self.archive(slot, handoff.LANES)
        self.receipts()

    def startPatch(self, manager):
        self.addCleanup(manager.stop)
        return manager.start()

    def archive(self, slot, lanes):
        device = self.result['devices'][slot]
        name = device['job']
        path = self.attempt/(name+'.tar.gz')
        with tarfile.open(path, 'w:gz') as archive:
            for lane in lanes:
                member = tarfile.TarInfo(f'.neural/{name}/{lane}/0039.pt')
                raw = (name+lane).encode()
                member.size = len(raw)
                archive.addfile(member, BytesIO(raw))
        device['archive'] = digest(path.read_bytes())

    def receipts(self):
        lines = ['dual plan cloud-frontier-e849 '+handoff.LAUNCH, 'attempt '+self.attempt.name]
        lines.extend(f"{d['job']} completed 1 80 {d['archive']} terminal" for d in self.result['devices'])
        (self.attempt/'campaign.log').write_text('\n'.join(lines))

    def test_fixed_rate_contrast_carries_each_sibling_forward_once(self):
        import circuit_rule as rule
        raw, _ = handoff.seal(self.attempt)
        course = rule.Course(raw, digest(raw))
        staged = {}
        exec(rule.binding(raw), staged)
        assignments = []
        for job, seeds in rule.SEEDS.items():
            for slot, seed in enumerate(seeds):
                lane = handoff.LANES[slot]
                workload = rule.WORKLOADS[f'{job}-{slot}']
                record = course.assignment(seed, lane, workload)
                self.assertEqual(staged['assignment'](seed, lane, workload), record)
                self.assertEqual(record['rate'], (3e-6, 6e-6)[slot ^ int(job == 'circuit-b')])
                self.assertEqual(record['parent']['lane'], slot)
                self.assertEqual(record['parent']['job'], 'frontier-'+job[-1])
                self.assertEqual(rule.checkpoint(Path('.neural')/job, slot),
                                 Path('.neural/study')/job/'lane1.pt' if slot else Path('.neural')/job/'scratch.pt')
                args = SimpleNamespace(output=Path(job)/lane, seed=seed, lr=record['rate'],
                                       epochs=2, entropy=.003)
                self.assertEqual(vars(course.ppo_args(args, record)), vars(args))
                args.lr = 6e-6 if args.lr == 3e-6 else 3e-6
                with self.assertRaises(ValueError):
                    course.ppo_args(args, record)
                with self.assertRaises(ValueError):
                    course.assignment(seeds[1-slot], lane, workload)
                with self.assertRaises(ValueError):
                    course.assignment(seed, lane, record['parent']['workload'])
                assignments.append(record)
        for key in ('checkpoint', 'seed', 'workload'):
            self.assertEqual(len({a['parent'][key] for a in assignments}), 4)

    def test_four_physical_endpoints_and_ages_without_loading(self):
        with patch.object(torch, 'load', side_effect=AssertionError('No deserialization on operator')):
            raw, blobs = handoff.seal(self.attempt)
        self.verify.assert_called_once_with(self.attempt)
        parents = handoff.decode(raw, digest(raw))
        for job, pair in parents.items():
            for j, (lane, parent) in enumerate(pair.items()):
                self.assertEqual(blobs[job][lane], ('frontier-'+job[-1]+lane).encode())
                self.assertEqual(parent['adam_steps'], parent['origin']['parent']['adam_steps']+15000+j)
                with self.assertRaises(ValueError):
                    handoff.admit(parent, job, lane, blobs[job][handoff.LANES[1-j]])
        with self.assertRaises(ValueError):
            handoff.decode(raw, '1'*64)
        with self.assertRaises(ValueError):
            handoff.decode(raw, None)

    def test_unsigned_mismatched_and_duplicate_archives(self):
        (self.attempt/'campaign.log').write_text('')
        with self.assertRaises(ValueError):
            handoff.seal(self.attempt)
        self.verify.assert_not_called()
        for lanes in [('lane1',), ('lane0', 'lane0', 'lane1')]:
            self.archive(0, lanes)
            self.receipts()
            with self.assertRaises(ValueError):
                handoff.seal(self.attempt)
        self.archive(0, handoff.LANES)
        self.receipts()
        with (self.attempt/'frontier-a.tar.gz').open('ab') as f:
            f.write(b'changed')
        with self.assertRaises(ValueError):
            handoff.seal(self.attempt)

    def test_reject_resigned_swaps_repeats_and_missing_or_changed_lineage(self):
        raw, _ = handoff.seal(self.attempt)
        for fault in ('swap', 'repeat', 'missing', 'origin', 'age'):
            doc = json.loads(raw)
            pair = doc['parents']['circuit-b']
            if fault == 'swap':
                pair['lane0'], pair['lane1'] = pair['lane1'], pair['lane0']
            elif fault == 'repeat':
                pair['lane0']['checkpoint'] = pair['lane1']['checkpoint']
            elif fault == 'missing':
                del pair['lane1']
            elif fault == 'origin':
                pair['lane0']['origin']['seed'] += 1
            else:
                pair['lane0']['adam_steps'] = 1
            changed = handoff.canonical(doc)
            with self.assertRaises(ValueError):
                handoff.decode(changed, digest(changed))

    def optimizer(self, lane, rate):
        raw, _ = handoff.seal(self.attempt)
        parent = handoff.decode(raw, digest(raw))['circuit-a'][lane]
        record = dict(seed=1501, parent=parent, rate=rate)
        root = Path('.neural/circuit-a')
        path = root/'scratch.pt' if lane == 'lane0' else Path('.neural/study/circuit-a/lane1.pt')
        args = SimpleNamespace(output=root/lane, checkpoint=path, lr=rate, seed=record['seed'],
                               iterations=240, device='cuda')
        model = torch.nn.Linear(3, 2)
        model.spec, model.config = {'version': 2}, {}
        opt = torch.optim.AdamW(model.parameters(), lr=rate)
        saved = torch.optim.AdamW(model.parameters(), lr=handoff.BASE).state_dict()
        for i, p in enumerate(model.parameters()):
            saved['state'][i] = dict(step=torch.tensor(float(parent['adam_steps'])),
                                     exp_avg=torch.full_like(p, .1), exp_avg_sq=torch.full_like(p, .02))
        meta = dict(teacher_free=True, games=17280, profile=handoff.PROFILE, ppo_no_prefill=True,
                    catalogue_padding=True, source='.neural/frontier-a/scratch.pt', warm_rate=parent['origin'])
        state = dict(metadata=meta, step=80, model=model.state_dict(), optimizer=saved,
                     schema=model.spec, config=model.config)
        return model, opt, state, args, record

    def test_both_rates_preserve_parent_and_full_moments(self):
        for lane, rate in zip(handoff.LANES, (3e-6, 6e-6)):
            model, opt, state, args, record = self.optimizer(lane, rate)
            original = deepcopy(state)
            handoff.restore(model, opt, state, args, record)
            self.assertEqual(state['metadata'], original['metadata'])
            self.assertEqual(state['optimizer']['param_groups'], original['optimizer']['param_groups'])
            torch.testing.assert_close(state['optimizer']['state'], original['optimizer']['state'])
            torch.testing.assert_close(opt.state_dict()['state'], original['optimizer']['state'])
            self.assertEqual(opt.param_groups[0]['lr'], rate)

    def test_bad_age_missing_slot_source_or_old_rate_fails(self):
        model, opt, state, args, record = self.optimizer('lane1', 6e-6)
        for fault in ('age', 'missing', 'old_rate', 'source', 'nonfinite'):
            wrong = deepcopy(state)
            saved = wrong['optimizer']
            if fault == 'age':
                saved['state'][1]['step'] -= 1
            elif fault == 'missing':
                del saved['state'][0]
            elif fault == 'old_rate':
                saved['param_groups'][0]['lr'] = 6e-6
            elif fault == 'source':
                wrong['metadata']['warm_rate']['seed'] += 1
            else:
                saved['state'][1]['exp_avg'].fill_(float('nan'))
            with self.assertRaises(ValueError):
                handoff.restore(model, opt, wrong, args, record)
            self.assertFalse(opt.state)

    def test_queue_resume_keeps_its_own_moments_and_rate(self):
        model, opt, state, args, record = self.optimizer('lane1', 6e-6)
        state['metadata'].update(source=str(args.checkpoint), warm_rate=record)
        state['optimizer']['param_groups'][0]['lr'] = args.lr
        handoff.restore(model, opt, state, args, record)
        self.assertFalse(opt.state)
        with self.assertRaises(ValueError):
            handoff.restore(model, opt, state, args, dict(record, rate=3e-6))
        state['optimizer']['param_groups'][0]['lr'] = 3e-6
        with self.assertRaises(ValueError):
            handoff.restore(model, opt, state, args, record)


if __name__ == '__main__':
    unittest.main()
