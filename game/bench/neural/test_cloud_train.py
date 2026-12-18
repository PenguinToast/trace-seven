"""Exercise rental isolation and continuity without a provider, API key or GPU."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import MagicMock, Mock, call, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cloud_train as c
import cloud_vast as v


class SnapshotFailover(unittest.TestCase):
    mib = 1024**2
    directory = '/tmp/trace7-' + 'e'*24

    def setUp(self):
        self.enterContext(patch.dict(sys.modules, paramiko=Mock(SSHException=ConnectionError)))
        self.enterContext(patch.dict(c.os.environ, TRACE7_SNAPSHOT_FAILOVER='1'))
        self.clock = self.enterContext(patch.object(c, 'time'))
        self.clock.monotonic.return_value = 0
        self.status = self.enterContext(patch.object(c, 'status', return_value=0))
        self.path = Path(self.enterContext(tempfile.TemporaryDirectory())) / 'pending'
        self.data = b'x' * self.mib

    def worker(self, size, seconds=45):
        ssh = MagicMock()
        ssh._trace7_alternate_route = (42, 'pin', True)
        ssh.get_transport.return_value.get_remote_server_key.return_value.fingerprint = 'pin'
        files = ssh.open_sftp.return_value.__enter__.return_value
        files.stat.return_value.st_size = size
        src = files.open.return_value.__enter__.return_value
        def read(n):
            self.clock.monotonic.return_value += seconds
            return self.data[:n]
        src.read.side_effect = read
        return ssh, src

    def test_one_switch_after_full_interval_resumes_verified_tail_even_if_both_slow(self):
        size = 35 * self.mib
        old, first = self.worker(size)
        new, second = self.worker(size)
        budget = Mock(max_bytes=2 * size)
        budget.reserve.return_value = size
        self.status.side_effect = [None, None, 0]
        def save(ssh, files, code):
            if code is None:
                c.receive(files, 'snapshot.tar.gz', self.path, size, resume_from=(ssh, self.directory), budget=budget)
        def reconnect(*, reconnect):
            self.assertTrue(reconnect)
            self.assertEqual(v._retry_route.get(), (42, 'pin', True))
            self.assertEqual(self.path.read_bytes(), self.data * 2)
            return new
        connect = Mock(side_effect=reconnect)
        prefix_hash = c.sha256(self.data * 2).hexdigest()
        with patch.object(c, 'execute', return_value=prefix_hash) as check:
            result = c.monitor(connect, old, self.directory, 'job', save,
                               progress=lambda: (0, self.path.stat().st_size))
        self.assertIs(result, new)
        self.assertEqual(first.read.call_count, 2)
        self.assertEqual(second.read.call_count, 33)
        self.assertIsNone(v._retry_route.get())
        connect.assert_called_once_with(reconnect=True)
        check.assert_called_once_with(new, f'head -c {2*self.mib} -- {self.directory}/snapshot.tar.gz | sha256sum')
        second.seek.assert_called_once_with(2 * self.mib)
        self.assertEqual(budget.reserve.call_args_list, [call(size), call(0), call(33*self.mib)])
        self.assertEqual(self.path.stat().st_size, size)

    def test_final_snapshot_declines_changed_prefix_after_reroute(self):
        size = 34 * self.mib
        old, _ = self.worker(size)
        new, second = self.worker(size)
        def save(ssh, files, code):
            self.assertEqual(code, 0)
            c.receive(files, 'snapshot.tar.gz', self.path, size, resume_from=(ssh, self.directory))
        with patch.object(c, 'execute', return_value='changed'), self.assertRaisesRegex(ValueError, 'prefix changed'):
            c.monitor(Mock(return_value=new), old, self.directory, 'job', save, progress=lambda: (1, 0))
        self.assertEqual(self.path.read_bytes(), self.data * 2)
        second.read.assert_not_called()

    def test_read_timeout_can_switch_once_but_does_not_extend_retry_limit(self):
        ssh, src = self.worker(34 * self.mib)
        src.read.side_effect = TimeoutError()
        routes = []
        def connect(*, reconnect):
            routes.append(v._retry_route.get())
            return ssh
        def save(client, files, code):
            dest = MagicMock()
            dest.exists.return_value = False
            c.receive(files, 'snapshot.tar.gz', dest, 34 * self.mib, resume_from=(client, self.directory))
        with self.assertRaises(TimeoutError):
            c.monitor(connect, ssh, self.directory, 'job', save, progress=lambda: (0, 0))
        self.assertEqual(routes, [(42, 'pin', True), None, None])
        self.assertEqual(src.read.call_count, 4)

    def test_ineligible_slow_or_healthy_transfers_keep_the_connection(self):
        # Mock the local sink for all non-interrupted cases.
        for case in ['disabled', 'one route', 'nonresumable', 'log', 'short tail', 'at threshold', 'budget']:
            with self.subTest(case=case):
                size = (32 if case == 'short tail' else 64) * self.mib
                ssh, src = self.worker(size, seconds=4 if case == 'at threshold' else 92)
                if case == 'one route':
                    del ssh._trace7_alternate_route
                c.os.environ['TRACE7_SNAPSHOT_FAILOVER'] = '0' if case == 'disabled' else '1'
                budget = Mock(max_bytes=size) if case == 'budget' else None
                if budget:
                    budget.reserve.return_value = size
                def save(client, files, code):
                    name = 'job.log' if case == 'log' else 'snapshot.tar.gz'
                    dest = MagicMock()
                    dest.exists.return_value = False
                    resume = None if case in ('nonresumable', 'log') else (client, self.directory)
                    c.receive(files, name, dest, size, resume_from=resume, budget=budget)
                connect = Mock()
                self.assertIs(c.monitor(connect, ssh, self.directory, 'job', save, progress=lambda: (1, 0)), ssh)
                connect.assert_not_called()
                self.assertEqual(src.read.call_count, size // self.mib)


class Controller(unittest.TestCase):
    def test_failed_deal_prefixes_stay_separate_from_verified_checkpoints(self):
        files = Mock()
        def receive(client, name, target, limit):
            self.assertIs(client, files)
            if name.endswith('.failed.json'):
                target.write_bytes(b'[[0,1]]')
            else:
                raise FileNotFoundError(name)

        with tempfile.TemporaryDirectory() as d, patch.object(c, 'receive', side_effect=receive) as get:
            root = Path(d)
            c.diagnostics(files, 'scratch', root, 3, failed=True)
            self.assertEqual([p.name for p in root.iterdir()], ['0003.failed.json'])
            self.assertEqual(get.call_args.args[1], 'scratch/train/0003.failed.json')
            c.diagnostics(files, 'scratch', root, 3, failed=False)
            self.assertEqual((root / '0003.failed.json').read_bytes(), b'[[0,1]]')
            self.assertFalse((root / '0003.pt').exists())

    def test_plan_detects_schedule_or_ancestry_changes(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / 'source.tar.gz').write_bytes(b'source')
            folder = root / 'attempt'
            folder.mkdir()
            for lane in c.LANES:
                (root / lane).mkdir()
                (root / lane / 'initial.pt').write_bytes(lane.encode())
                (root / lane / 'workload.json').write_text('{"rounds":[{"games":432},{"games":432}]}')
            a, b = (c.recipe(root, lane) for lane in c.LANES)
            self.assertTrue(a['teacher_free'])
            self.assertFalse(b['teacher_free'])
            self.assertNotEqual(a['initial'], b['initial'])
            def restored(destination):
                destination.mkdir()
                (destination / 'plan.json').write_text(json.dumps(a))
                return dict(step=1)
            storage = Mock()
            storage.restore.side_effect = restored
            (root / 'source.tar.gz').write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'Mismatched restore'):
                c.restore(root, {'scratch': storage}, folder)

    def test_resume_global_step(self):
        plan = dict(lane='scratch', rounds=8, flags=['--iterations', '8'])
        new = c.training_command('scratch', plan, 0, 'a'*64, 8)
        self.assertIn('--checkpoint scratch/initial.pt', new)
        resumed = c.training_command('scratch', plan, 4, 'b'*64, 10)
        self.assertNotIn('--checkpoint', resumed)
        self.assertIn('--resume scratch/0003.pt --resume-sha256 ' + 'b'*64, resumed)
        self.assertIn('--iterations 8', resumed)
        with self.assertRaises(ValueError):
            c.training_command('scratch', plan, 8, 'c'*64, 10)
        with self.assertRaises(ValueError):
            c.training_command('imitation', plan, 0, 'd'*64, 10)

    def test_matching_label_and_id_required_for_deletion(self):
        label = 'trace7-neural-' + 'a'*32
        lease = dict(id=51, label=label)
        api = Mock()
        unrelated = dict(id=123, label='other')
        api.instances.return_value = [unrelated, dict(lease, id=56)]
        with self.assertRaises(RuntimeError):
            v.owned(api, lease)
        api.instances.return_value = [unrelated, lease, lease]
        with self.assertRaises(RuntimeError):
            v.owned(api, lease)
        with tempfile.TemporaryDirectory() as d, patch.object(v.time, 'sleep'):
            receipt = Path(d) / 'lease.json'
            receipt.write_text(json.dumps(lease))
            api.instances.side_effect = [[lease, unrelated], [unrelated], [unrelated]]
            v.release(api, receipt)
            api.call.assert_called_once_with('DELETE', 'instances/51', {})
            self.assertTrue(receipt.with_suffix('.closed').exists())

    def test_offer_is_bid_even_if_current_contract_is_not(self):
        base = dict(gpu_name='RTX 4090', id=7, num_gpus=1, direct_port_count=2,
                    cpu_cores_effective=12, cpu_ram=32000, cuda_max_good=13., duration=8000,
                    cpu_arch='amd64', verification='verified', storage_total_cost=.01,
                    min_bid=.20, dph_total=.21, is_bid=False, inet_up_cost=0., inet_down_cost=0.)
        api = object.__new__(v.Vast)
        api.call = Mock(return_value=dict(offers=[base, dict(base, gpu_name='RTX 5090',
                                                             min_bid=.18, dph_total=.19, id=8),
                                                  dict(base, id=3, verification='unverified'),
                                                  dict(base, id=2, min_bid=.11, dph_total=.29),
                                                  dict(base, id=1, cpu_ram=4000)]))
        offers = api.offers(24, 1)
        self.assertEqual([o['id'] for o in offers], [8, 7])
        self.assertEqual(api.call.call_args.args[2]['type'], 'bid')
        reliable = dict(base, reliability2=.99)
        self.assertEqual(list(v.eligible([reliable, dict(base, reliability2=.91)], 2)), [reliable])
        api.call.return_value = dict(new_contract=77)
        self.assertEqual(api.rent(offers[0], 24, c.IMAGE, 'label'), 77)
        args = api.call.call_args.args
        self.assertEqual(args[:2], ('PUT', 'asks/8'))
        self.assertAlmostEqual(args[2]['price'], .1801)
        self.assertEqual(args[2]['env'], {})
        self.assertEqual(args[2]['runtype'], 'ssh_direct')
