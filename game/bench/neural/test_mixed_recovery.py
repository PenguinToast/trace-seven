"""E1205. Offline publication, recovery and retirement with synthetic CPU checkpoints."""
from contextlib import chdir
from dataclasses import replace
import json
from pathlib import Path
import shlex
import sys
import tarfile
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import async_cloud as cloud
import mixed_control_package as package
import mixed_deploy as deploy
import mixed_response as mixed
from mixed_restore import history, restore
from mixed_retire import command, retire
from mixed_snapshot import mixed_snapshot
from native_resume import VERSION
import response_plan as plan
from response_plan import canonical, digest


class MixedRecovery(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        self.job = deploy.jobs()[0]
        self.name = self.job['name']
        self.output = Path(self.job['outputs'][0])
        self.output.mkdir(parents=True)
        Path('reports').mkdir()
        (Path('reports')/(self.name+'.log')).write_bytes(b'log')
        self.archive = Path('snapshot.tar.gz')
        self.inputs = Path('inputs.tar.gz')
        self.plan = Path('study')
        self.plan.mkdir()

    def package(self):
        # Replace only external identities. Exercise the production schedule,
        # mask, chain, seat audit, optimizer age and recovery checks.
        origins = {'sustain-'+d: {'lane'+str(i): dict(
            job='sweep-'+d, lane=i, update=240, adam_steps=100,
            checkpoint=digest((d+str(i)).encode()), rate=3e-6 if d+str(i) in plan.ACTIVE else 6e-6)
            for i in (0, 1)} for d in 'ab'}
        raw = canonical(dict(parents=origins))
        (self.plan/'origins.json').write_bytes(raw)
        self.enterContext(patch.object(plan, 'ORIGINS', digest(raw)))
        pairs = [[dict(format=f)]*2 for f in mixed.mix.FORMATS]
        self.rounds = [dict(games=len(pairs), seed=str(i), pairs=pairs) for i in range(plan.ROUNDS)]
        raw = canonical(dict(rounds=self.rounds))
        for key in plan.ACTIVE:
            (self.plan/(key+'.json')).write_bytes(raw)
        spec = canonical(dict(pins={k: dict(full=digest(raw)) for k in plan.ACTIVE}))
        self.enterContext(patch.object(mixed.base, 'STUDY', digest(spec)))
        (self.plan/'schedule.json').write_bytes(spec)
        schedule = package._schedule(self.plan, False)
        (self.plan/'mixed.json').write_bytes(canonical(schedule))
        self.bound = schedule['bindings'][self.name]
        pins = {k+'.pt': row['checkpoint'] for k, row in plan.parents(self.plan).items()}
        pins.update({p.name: digest(p.read_bytes()) for p in self.plan.iterdir()})
        raw = canonical(pins)
        self.enterContext(patch.object(package, 'INPUTS', digest(raw)))
        (self.plan/'inventory.json').write_bytes(raw)
        self.pack()

    def pack(self):
        with tarfile.open(self.inputs, 'w:gz') as tar:
            for path in self.plan.iterdir():
                tar.add(path, arcname=deploy.STUDY+path.name)

    def update(self, i):
        b, work = self.bound, self.rounds[i]
        prev = json.loads((self.output/f'{i-1:04d}.response.json').read_bytes()) if i else {}
        parent = prev.get('checkpoint', b['parent'])
        n = work['games']
        settings = dict(work, parallel=384, forced_passes=True, live_ice=True, subroutines=True,
                        captions=True, access_links=True, current_links=True, run_history=True,
                        mode='policy', warmup=0)
        rows = dict(corp=n, runner=n)
        choices = [[1, 0]]*n
        proof = dict(rows=rows, decisions=rows, by_seat=dict(corp='c'*64, runner='d'*64),
                     mask_sha256=digest(canonical(mixed.mix.assignment(b['seed'], i, b['replicate']))),
                     rollout_sha256='a'*64, behavior_sha256='b'*64)
        checked = [dict(deal=j, steps=2, passes=0, winner='corp', digest='e'*64) for j in range(n)]
        audit = dict(checked=checked, replayed=[], disputed=[], iteration=i, seed=work['seed'],
                     rollout_sha256=proof['rollout_sha256'], behavior_sha256=proof['behavior_sha256'])
        chain = mixed.base.commitment(prev.get('chain', parent), parent, i, b, proof, audit, choices)
        cfg = dict(seed=b['seed'], epochs=2, lr=3e-6, kl_penalty=.2, entropy=.003, batch=1024, length=16)
        saved = dict(audit=audit, version=VERSION, config=cfg, initial_sha256=b['parent'],
                     teacher_free=True, workload_sha256=b['workload'], device='cuda', bf16=True, next_iteration=i+1)
        meta = dict(mixed.base.RECIPE, specialist='corp', teacher_free=True, response=b, proof=proof,
                    profile='manual-compact-9-pass', games=(i+1)*n, response_chain=chain, resume=saved)
        optimizer = dict(state={0: dict(step=torch.tensor(100+2*(i+1)))})
        path = self.output/f'{i:04d}.pt'
        torch.save(dict(metadata=meta, optimizer=optimizer, step=2*(i+1)), path)
        padding = {k: dict(live=n, allocated=n) for k in ('steps', 'board', 'actions')}
        epoch = dict(steps=n, choices=n, batches=1, padding=padding, value_mse=0, entropy=0,
                     behavior_kl=0, clip_fraction=0)
        encoder = dict(eligible=0, dynamic=2, captures=0, capture_host_s=0, readout=n*2, projected=1, dense=n*4)
        marker = dict(index=i, previous=parent, seconds=1, proof=proof, chain=chain, wins=n,
                      binding=b, checkpoint=digest(path.read_bytes()),
                      training=dict(seconds=1, ppo=[epoch]*2, encoder=encoder))
        for suffix, data in (('.json', settings), ('.choices.json', choices),
                             ('.audit.json', dict(audit, streamed=True)), ('.response.json', marker)):
            path.with_suffix(suffix).write_bytes(canonical(data))

    def test_restore_partial_and_terminal_with_only_the_last_weights(self):
        self.package()
        self.update(0)
        self.update(1)
        (self.output/'0002.pt').write_bytes(b'pending')
        first = mixed_snapshot(self.job, False, 0)
        self.assertEqual(first, dict(count=2, sha256=digest(self.archive.read_bytes())))
        self.assertEqual(mixed_snapshot(self.job, False, 2), dict(count=2))
        with self.assertRaises(ValueError):
            restore(self.archive, self.inputs, self.name, 2, 'complete')
        dest = Path('export')
        checked = restore(self.archive, self.inputs, self.name, 2, 'partial', dest)
        self.assertFalse(checked['terminal'])
        self.assertEqual(checked['age'], 104)
        self.assertEqual([p.name for p in dest.glob('*.pt')], ['0001.pt'])
        for key in ('parent', 'runner', 'second_runner', 'replicate', 'schedule_sha256'):
            self.assertEqual(checked['training'][key], self.bound[key])
        with self.assertRaises(ValueError):
            restore(self.archive, self.inputs, self.name, 2, 'partial', dest)
        for i in range(2, plan.ROUNDS):
            self.update(i)
        partial = mixed_snapshot(self.job, False, 2)
        self.assertEqual(mixed_snapshot(self.job, True, plan.ROUNDS), partial)
        final = restore(self.archive, self.inputs, self.name, plan.ROUNDS, 'complete')
        self.assertTrue(final['terminal'])
        self.assertEqual(final['counts']['games'], 40*432)
        self.assertEqual(final['age'], 180)

    def test_reject_changed_plan_ancestry_mask_and_even_nonterminal_receipts(self):
        self.package()
        self.update(0)
        self.update(1)
        dest = Path('export')
        path = self.output/'0000.response.json'
        row = json.loads(path.read_bytes())
        for change in (dict(previous='1'*64), dict(binding=dict(self.bound, replicate=False)),
                       dict(binding=dict(self.bound, second_runner=self.bound['runner'])),
                       dict(proof=dict(row['proof'], mask_sha256='1'*64))):
            path.write_bytes(canonical(dict(row, **change)))
            mixed_snapshot(self.job, False, 0)
            with self.assertRaises(ValueError):
                restore(self.archive, self.inputs, self.name, 2, 'partial', dest)
            self.assertFalse(dest.exists())
        path.write_bytes(canonical(row))
        mixed_snapshot(self.job, False, 0)
        for name in ('origins.json', 'mixed.json', 'inventory.json'):
            file = self.plan/name
            raw = file.read_bytes()
            file.write_bytes(raw+b' ')
            self.pack()
            with self.assertRaises(ValueError):
                restore(self.archive, self.inputs, self.name, 2, 'partial', dest)
            file.write_bytes(raw)
            self.assertFalse(dest.exists())

    def test_reject_unexpected_jobs_unsafe_archive_and_changed_tip(self):
        self.package()
        self.update(0)
        with self.assertRaises(ValueError):
            mixed_snapshot(dict(self.job, args=[deploy.WORKER, 'a0', '1']), False, 0)
        mixed_snapshot(self.job, False, 0)
        with self.assertRaises(ValueError):
            history(self.archive, 'mixed-a0-1', 1, self.plan)
        with tarfile.open(self.archive, 'r:gz') as src, tarfile.open('extra.tar.gz', 'w:gz') as tar:
            for item in src:
                tar.addfile(item, src.extractfile(item))
            tar.add(self.output/'0000.pt', arcname='../outside')
        with self.assertRaisesRegex(ValueError, 'member'):
            history(Path('extra.tar.gz'), self.name, 1, self.plan)
        self.assertFalse(Path('outside').exists())
        (self.output/'0000.pt').write_bytes(b'changed')
        with self.assertRaises(ValueError):
            mixed_snapshot(self.job, False, 0)

    def test_only_retire_superseded_verified_weights_after_rechecking_every_original(self):
        self.package()
        for i in range(3):
            self.update(i)
        mixed_snapshot(self.job, False, 0)
        self.update(3)
        key = digest(b'launch')
        self.enterContext(patch.object(deploy, 'LAUNCH', key))
        folder = deploy.TARGET.absolute()/'attempt'
        folder.mkdir(parents=True)
        archive = folder/(self.name+'.tar.gz')
        self.archive.rename(archive)
        scope = dict(run=folder.parent.name, version=1, job=self.name, plan_sha256=key)
        job = cloud.Job(key, 0, 0, self.job, folder, SimpleNamespace(scope=scope))
        item = cloud.Item(key, self.name, 1, 0, cloud.filename(self.name, 1), archive.stat().st_size,
                          digest(archive.read_bytes()), False, dict(count=3, attempt=folder.name, md5='f'*32))
        record = dict(step=1, complete=False, sha256=item.digest)
        with self.assertRaises(ValueError):
            command(job, item, dict(record, complete=True))
        with self.assertRaises(ValueError):
            command(replace(job, index=2), item, record)
        program = shlex.split(command(job, item, record))[-1]
        pins = [digest((self.output/f'{i:04d}.response.json').read_bytes()) for i in range(3)]
        self.assertIn(repr(pins), program)
        path = self.output/'0001.pt'
        raw = path.read_bytes()
        path.write_bytes(b'changed')
        with self.assertRaises(ValueError):
            retire(self.name, pins)
        path.write_bytes(raw)
        with self.assertRaises(ValueError):
            retire(self.name, [*pins[:2], '0'*64])
        self.assertEqual(len(list(self.output.glob('*.pt'))), 4)
        self.assertEqual(retire(self.name, pins)['files'], 2)
        self.assertEqual(retire(self.name, pins)['files'], 0)
        self.assertEqual(sorted(p.stem for p in self.output.glob('*.pt')), ['0002', '0003'])
        self.assertEqual(mixed_snapshot(self.job, False, 3)['count'], 4)


if __name__ == '__main__':
    unittest.main()
