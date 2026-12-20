"""The E851 four-parent schedule, restored AdamW age and audited actor gate."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_circuit as worker
import descriptor_gate
import duplex_worker
import stock_gate
import stream_epoch
from test_shared_epoch import marker
from test_stock_gate import ARENA, INDEXED


def receipt(name, slot, i):
    lane = worker.LANES[slot]
    workload = worker.WORKLOADS[f'{name}-{slot}']
    parent = dict(checkpoint=name+lane, adam_steps=200+slot)
    log = marker()
    log[0].update(iteration=i, games=432, teacher_free=True, replayed=[], streamed=True, verified=432)
    timer = log[-1]
    timer['effective_lr'] = worker.rate(name, slot)
    timer['warm_rate'].update(seed=worker.SEEDS[name][slot], rate=timer['effective_lr'], parent=parent,
                              workload=workload)
    timer['shared']['library'] = stream_epoch.LIBRARIES['cuda']
    return dict(identity=dict(worker=worker.circuit_parents.WORKER, initial=parent['checkpoint'],
                              workload=workload), log=log,
                upload=dict(job=name, lane=lane, iteration=i, indexed=True, primary=INDEXED, arena=ARENA),
                stage=dict(carry=False, fallback=False, frames=0, rows=0))


class Circuit(unittest.TestCase):
    def test_full_and_rehearsal_commands_select_each_own_parent_and_rate(self):
        for smoke in (False, True):
            parents, seeds, rates = set(), set(), []
            for name, pair in worker.SEEDS.items():
                root = Path('.neural')/name
                for slot, seed in enumerate(pair):
                    cmd = worker.command(root, slot, seed, worker.EXE, smoke)
                    def option(key):
                        return cmd[cmd.index('--'+key)+1]
                    self.assertEqual(Path(option('checkpoint')),
                                     Path('.neural/study')/name/'lane1.pt' if slot else root/'scratch.pt')
                    self.assertEqual(Path(cmd[0]), root/f'lane{slot}-workload.json')
                    self.assertEqual(option('iterations'), '4' if smoke else '240')
                    self.assertEqual(option('epochs'), '2')
                    self.assertEqual(option('audit-workers'), '2' if smoke else '12')
                    self.assertIn('--stream-audit', cmd)
                    self.assertIn('--repair-mismatches', cmd)
                    parents.add(option('checkpoint'))
                    seeds.add(option('seed'))
                    rates.append(float(option('lr')))
                    with self.assertRaises(ValueError):
                        worker.command(root, 1-slot, seed, worker.EXE, smoke)
            self.assertEqual((len(parents), len(seeds), rates), (4, 4, [3e-6, 6e-6, 6e-6, 3e-6]))

    def test_each_restored_prefix_counts_both_passes_and_rejects_swapped_origins(self):
        for name in worker.SEEDS:
            for slot, lane in enumerate(worker.LANES):
                root = Path('.neural')/name
                row = receipt(name, slot, 0)
                record = row['log'][-1]['warm_rate']
                adapter = SimpleNamespace(assignment=Mock(return_value=record))
                files = {worker.checkpoint(root, slot): name+lane,
                         root/(lane+'-workload.json'): record['workload']}
                with (patch.object(worker.queue, 'digest', side_effect=files.__getitem__),
                      patch.object(worker.queue, 'read', return_value=row)):
                    self.assertEqual(worker.prefix(adapter, root/lane, 1, False), 204+slot)
                    adapter.assignment.assert_called_once_with(worker.SEEDS[name][slot], lane, record['workload'])
                    row['identity']['initial'] = name+worker.LANES[1-slot]
                    with self.assertRaisesRegex(ValueError, 'prefix'):
                        worker.prefix(adapter, root/lane, 1, False)

    def test_fast_verifier_preserves_original_checks_and_does_not_change_legacy_gate(self):
        log = receipt('circuit-a', 1, 239)['log']
        self.assertIs(worker.verify(log), log[-1]['ordered_ppo'])
        with self.assertRaises(ValueError):
            stream_epoch.verify(log)
        log[-1]['warm_rate']['seed'] = worker.SEEDS['circuit-a'][0]
        with self.assertRaisesRegex(ValueError, 'rate'):
            worker.verify(log)
        log[-1]['warm_rate']['seed'] = worker.SEEDS['circuit-a'][1]
        log[-1]['shared']['passes'][1]['steps'] -= 1
        with self.assertRaises(ValueError):
            worker.verify(log)

    def test_recover_after_midpoint_requires_indexed_actor_and_ordinary_rows_to_end(self):
        root = Path('.neural/circuit-a/lane0')
        manifest = dict(commands=[['input', str(root)]], starts=[121, 120],
                        rounds=240, serial=False, smoke=False)
        queue = SimpleNamespace(read=Mock(side_effect=lambda p: manifest if p.name == 'run.json'
                              else receipt('circuit-a', 0, int(p.name[:4]))), receipt=Mock())
        gate = worker.CROSSOVER
        folder = Path(self.enterContext(TemporaryDirectory()))
        with (patch.dict(sys.modules, arena=SimpleNamespace(play=Mock()), streaming_resident=Mock()),
              gate.install(folder, 0, queue)):
            actor = duplex_worker._Gate(folder, 0, manifest['starts'], False, 0, None)
            self.assertEqual(actor.index, 242)
            self.assertTrue(stock_gate.enabled(0, 239))
            self.assertFalse(descriptor_gate.enabled(0, 239))
        self.assertEqual([c.args[0] for c in queue.read.call_args_list if c.args[0].suffixes == ['.ready', '.json']],
                         [root/f'{i:04d}.ready.json' for i in range(121)])
        self.assertIs(descriptor_gate.enabled, stock_gate.enabled)
        for index in (0, 8, 39, 40, 119, 120, 239):
            row = receipt('circuit-a', 0, index)
            path = root/f'{index:04d}.ready.json'
            self.assertTrue(gate.verify_receipt(path, row)['indexed'])
            row['stage']['carry'] = True
            with self.assertRaisesRegex(ValueError, 'descriptor'):
                gate.verify_receipt(path, row)
        with self.assertRaisesRegex(ValueError, 'cursor'):
            gate.verify_receipt(root/'0240.ready.json', receipt('circuit-a', 0, 240))


if __name__ == '__main__':
    unittest.main()
