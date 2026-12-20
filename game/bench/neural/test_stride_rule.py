"""Check the E900 queue against four independent synthetic E859 endpoints."""
from contextlib import chdir
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import queue_stride as queue
import relay_rule as prior
import stride_parents as parents
from stride_parents import canonical, digest
import stride_referee
import stride_rule as rule


class StrideRule(unittest.TestCase):
    def setUp(self):
        self.enterContext(chdir(self.enterContext(TemporaryDirectory())))
        streams, pins = {}, {}
        for job in rule.SEEDS:
            source = 'relay-'+job[-1]
            pair, lineage = {}, []
            for slot, lane in enumerate(rule.LANES):
                origin = dict(job=source, lane=slot, seed=prior.SEEDS[source][slot],
                              workload=prior.WORKLOADS[f'{source}-{slot}'], rate=prior.rate(source, slot),
                              initial=digest((source+lane+'-start').encode()), initial_steps=1000+slot)
                lineage.append(digest(canonical(origin)))
                path = rule.checkpoint(Path('.neural')/job, slot)
                path.parent.mkdir(parents=True, exist_ok=True)
                data = (source+lane+'-end').encode()
                path.write_bytes(data)
                pair[lane] = dict(origin, archive=digest(source.encode()), checkpoint=digest(data),
                                  adam_steps=300000+origin['seed'])
            streams[job], pins[job] = pair, tuple(lineage)
        self.enterContext(patch.dict(parents.ORIGINS, pins))
        self.raw = canonical(dict(version=1, plan=parents.PLAN, launch=parents.LAUNCH, updates=240,
                                  report=digest(b'synthetic'), parents=streams))

    def test_generated_course_and_queue_agree_on_every_stream(self):
        binding = rule.binding(self.raw)
        pins = queue.scripts(self.raw)
        self.assertEqual(pins['warm_rate.py'], digest(binding))
        self.assertEqual(pins['native_audit.py'], stride_referee.SCRIPTS['native_audit.py'])
        adapter = {}
        exec(binding, adapter)
        self.assertIs(adapter['restore'], parents.restore)
        for job, seeds in rule.SEEDS.items():
            root = Path('.neural')/job
            self.assertEqual(prior.rate('relay-'+job[-1], 1), rule.rate(job, 1))
            for slot, lane in enumerate(rule.LANES):
                seed = seeds[slot]
                workload = root/(lane+'-workload.json')
                workload.write_bytes((job+lane).encode())
                record = adapter['assignment'](seed, lane, digest(workload.read_bytes()))
                cmd = queue.command(root, slot, seed, queue.EXE, False)
                self.assertEqual(Path(cmd[cmd.index('--checkpoint')+1]), rule.checkpoint(root, slot))
                self.assertEqual(float(cmd[cmd.index('--lr')+1]), record['parent']['rate'])
                self.assertEqual(cmd[cmd.index('--iterations')+1], '240')
                self.assertEqual(cmd[cmd.index('--epochs')+1], '2')
                self.assertEqual(queue.prefix(adapter['course'], root/lane, 0, True),
                                 record['parent']['adam_steps'])
                with self.assertRaisesRegex(ValueError, 'assignment'):
                    queue.prefix(adapter['course'], root/lane, 0, False)
                with self.assertRaises(ValueError):
                    queue.command(root, slot, seeds[1-slot], queue.EXE, False)
                with self.assertRaisesRegex(ValueError, 'Repeated parent workload'):
                    adapter['assignment'](seed, lane, record['parent']['workload'])
                rule.checkpoint(root, slot).write_bytes(b'wrong parent')
                with self.assertRaisesRegex(ValueError, 'assignment'):
                    queue.prefix(adapter['course'], root/lane, 0, True)

    def test_reject_course_rate_switch_and_changed_learner(self):
        with patch.dict(rule.TREATMENT, {'stride-a': 0}), self.assertRaisesRegex(ValueError, 'rate'):
            rule.binding(self.raw)
        stale = queue.prior._fixed() | {'arena.py': digest(b'changed')}
        with patch.object(queue.prior, '_fixed', return_value=stale), self.assertRaisesRegex(ValueError, 'frozen'):
            queue.scripts(self.raw)


if __name__ == '__main__':
    unittest.main()
