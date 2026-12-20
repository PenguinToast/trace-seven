"""E900. Simulate terminal receipts and restore all four streams on CPU."""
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
import relay_results as previous
import stride_parents as stride
from stride_parents import LANES, canonical, digest


def assignment(seed, lane, workload):
    job, = [k for k, pair in previous.SEEDS.items() if seed in pair]
    rate = previous.plan.adapter.rate(job, LANES.index(lane))
    start = dict(checkpoint=digest(str(seed).encode()), adam_steps=300000+seed)
    return dict(seed=seed, parent=start, rate=rate, workload=workload)


class StrideParents(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(TemporaryDirectory())).resolve()/'cloud-relay-e859'
        self.attempt = root/'attempt-test'
        self.attempt.mkdir(parents=True)
        course = SimpleNamespace(assignment=assignment)
        self.signed = dict(plan=stride.PLAN, launch=stride.LAUNCH, inputs=stride.INPUTS, origins=stride.MANIFEST)
        self.enterContext(patch.object(previous.plan, 'TARGET', root))
        self.enterContext(patch.object(previous.plan, '_sealed',
                                       return_value=(self.signed, course, {'native.py': stride.WORKER})))
        # These tiny fixtures use separate lineage hashes. Never modify E859's reader.
        origins = {job: tuple(digest(canonical(stride.lineage(course, job, lane))) for lane in LANES)
                   for job in stride.ORIGINS}
        self.enterContext(patch.dict(stride.ORIGINS, origins))
        self.report = dict(games=414720, devices=[])
        self.verify = self.enterContext(patch.object(previous, 'report', return_value=self.report))
        self.log = self.attempt/'campaign.log'
        lines = ['dual plan cloud-relay-e859 '+stride.LAUNCH, 'attempt attempt-test']
        for i, name in enumerate(previous.SEEDS):
            path = self.attempt/(name+'.tar.gz')
            stats, endpoints = {}, {}
            with tarfile.open(path, 'w:gz') as out:
                for slot, lane in enumerate(LANES):
                    seed = previous.SEEDS[name][slot]
                    parent = assignment(seed, lane, previous.WORKLOADS[f'{name}-{slot}'])
                    stats[lane] = dict(seed=seed, parent=parent['parent']['checkpoint'], steps=400000+seed,
                                       rate=parent['rate'], updates=240, games=103680, epochs=2)
                    data = (name+lane).encode()
                    member = tarfile.TarInfo(f'.neural/{name}/{lane}/0239.pt')
                    member.size = len(data)
                    out.addfile(member, BytesIO(data))
                    endpoints[lane] = digest(data)
            archive = digest(path.read_bytes())
            self.report['devices'].append(dict(job=name, slot=i, games=207360, archive=archive,
                                               training=stats, endpoints=endpoints))
            lines.append(f'{name} completed 10 480 {archive} terminal')
        self.log.write_text('\n'.join(lines)+'\n')

    def test_reject_partial_receipts_wrong_package_rate_or_mutated_archive(self):
        text = self.log.read_text()
        self.log.write_text(text.replace('relay-b completed', 'relay-b backed up'))
        with self.assertRaisesRegex(ValueError, 'terminal receipts'):
            stride.seal(self.attempt)
        self.verify.assert_not_called()
        self.log.write_text(text)
        for key in ('inputs', 'origins'):
            with patch.dict(self.signed, {key: 'f'*64}), self.assertRaisesRegex(ValueError, 'E859 package'):
                stride.seal(self.attempt)
        stats = self.report['devices'][1]['training']['lane0']
        with patch.dict(stats, rate=stride.BASE), self.assertRaisesRegex(ValueError, 'E859 lane'):
            stride.seal(self.attempt)
        with (self.attempt/'relay-a.tar.gz').open('ab') as out:
            out.write(b'changed')
        with self.assertRaisesRegex(ValueError, 'Changed E859 archive'):
            stride.seal(self.attempt)

    def test_same_lane_and_rate_required_even_with_recomputed_manifest_hash(self):
        with patch.object(torch, 'load', side_effect=AssertionError('No operator deserialization')):
            raw, blobs = stride.seal(self.attempt)
        self.verify.assert_called_once_with(self.attempt)
        parents = stride.decode(raw, digest(raw))
        for job, pair in parents.items():
            with self.assertRaisesRegex(ValueError, 'swapped'):
                stride.admit(pair['lane0'], job, 'lane0', blobs[job]['lane1'])
            for key in ('origin', 'seed', 'workload', 'initial', 'rate', 'checkpoint'):
                doc = json.loads(raw)
                doc['parents'][job]['lane0'][key] = pair['lane1'][key]
                bad = canonical(doc)
                with self.subTest(job=job, key=key), self.assertRaises(ValueError):
                    stride.decode(bad, digest(bad))
        self.assertEqual(set(stride.prior.ORIGINS), set(previous.SEEDS))

    def test_continue_each_adam_state_without_switching_rates_or_random_streams(self):
        raw, _ = stride.seal(self.attempt)
        for job, pair in stride.decode(raw, digest(raw)).items():
            for slot, lane in enumerate(LANES):
                p = pair[lane]
                rate, seed = p['rate'], stride.SEEDS[job][slot]
                original = assignment(p['seed'], lane, p['workload'])
                root = Path('.neural')/job
                source = previous.plan.adapter.checkpoint(root.with_name(p['job']), slot)
                dest = root/'scratch.pt' if slot == 0 else Path('.neural/study')/job/'lane1.pt'
                args = SimpleNamespace(output=root/lane, checkpoint=dest, seed=seed, lr=rate)
                model = torch.nn.Linear(3, 2)
                model.spec, model.config = dict(version=2), {}
                opt = torch.optim.AdamW(model.parameters(), lr=rate)
                saved = opt.state_dict()
                for k, param in enumerate(model.parameters()):
                    saved['state'][k] = dict(step=torch.tensor(float(p['adam_steps'])),
                                             exp_avg=torch.full_like(param, .01+k),
                                             exp_avg_sq=torch.full_like(param, .02+k))
                meta = dict(source=str(source), teacher_free=True, warm_rate=original, profile=stride.PROFILE,
                            games=103680, catalogue_padding=True, ppo_no_prefill=True)
                state = dict(step=480, metadata=meta, model=model.state_dict(), optimizer=saved,
                             schema=model.spec, config=model.config)
                record = dict(seed=seed, rate=rate, parent=p)
                for change in (dict(seed=p['seed']), dict(rate=3*stride.BASE-rate)):
                    with self.assertRaisesRegex(ValueError, 'inherited rate'):
                        stride.restore(model, opt, state, args, dict(record, **change))
                with patch.dict(meta, teacher_free=False), self.assertRaisesRegex(ValueError, 'policy'):
                    stride.restore(model, opt, state, args, record)
                with patch.dict(saved['state'][0], step=torch.tensor(480.)), self.assertRaisesRegex(ValueError, 'age'):
                    stride.restore(model, opt, state, args, record)
                self.assertFalse(opt.state)
                stride.restore(model, opt, state, args, record)
                torch.testing.assert_close(opt.state_dict(), saved, atol=0, rtol=0)


if __name__ == '__main__':
    unittest.main()
