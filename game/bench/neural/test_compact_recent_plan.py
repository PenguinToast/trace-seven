"""Exercise the E383 input boundary using a tiny, local package."""
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_recent_plan as plan
from horizon_inputs import PAST, SCRATCH, REFERENCES


TRIAL = '.neural/test-source/bench/neural/native_trial.py'
DECKS = '.neural/test-source/engine/decks.ts'


def originals():
    jobs = []
    for name in plan.HORIZON.seeds:
        root = '.neural/'+name
        args = [TRIAL, root, '--scratch', REFERENCES[SCRATCH], '--past', REFERENCES[PAST],
                '--exe', plan.HORIZON.exe]
        jobs.append(dict(name=name, args=args, outputs=[root, root+'-controls']))
    return jobs


class CompactRecentPlan(unittest.TestCase):
    def test_opposite_orders_have_separate_deals_and_unchanged_references(self):
        source = originals()
        actual = plan.jobs(source)
        for job, name, order in zip(actual, ('recent-i', 'recent-j'), ('control-first', 'recent-first'),
                                    strict=True):
            root = '.neural/'+name
            self.assertEqual(job, dict(name=name, args=[TRIAL, root, '--compact-recent', order,
                                                       '--scratch', REFERENCES[SCRATCH],
                                                       '--past', REFERENCES[PAST], '--exe', plan.EXE],
                                       outputs=[root, root+'-controls']))
        self.assertEqual(source, originals())
        source[1]['args'][5] = PAST
        with self.assertRaises(ValueError):
            plan.jobs(source)

    def test_only_the_simulator_can_change(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd().resolve()) as tmp:
            folder = Path(tmp)
            old, new, sim = folder/'old', folder/'new', folder/'sim'
            assets = {'bun': b'\x7fELFbun', plan.HORIZON.exe: b'\x7fELFold', TRIAL: b'trial',
                      DECKS: b'decks', REFERENCES[SCRATCH]: b'full', REFERENCES[PAST]: b'past'}
            for path, payload in assets.items():
                dest = old/'overlay'/path
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(payload)
            plan.cloud_queue.build(old, [dict(j, inputs=[TRIAL]) for j in originals()],
                                   assets, old/'overlay/bun')
            base = json.loads((old/'jobs.json').read_bytes())
            files = json.loads((old/'files.json').read_bytes())
            binary = b'\x7fELFnew'
            with patch.multiple(plan, SOURCE=old, SIM=sim, SIM_SHA=plan.digest(binary)):
                sim.write_bytes(assets[plan.HORIZON.exe])
                with self.assertRaisesRegex(ValueError, 'Changed E382'):
                    plan.assemble(new, base, files)
                sim.write_bytes(binary)
                plan.assemble(new, base, files)
                self.assertEqual(plan.verify_inputs(new, base, files)['files'], len(files))
                actual = plan.read_plan(new)[2]
                self.assertNotIn(plan.HORIZON.exe, actual)
                self.assertEqual(actual.pop(plan.EXE), plan.digest(binary))
                self.assertEqual(actual, {k: v for k, v in files.items() if k != plan.HORIZON.exe})
                # A repacked deck list with its own internally consistent hashes
                # still must not be substituted for the E367 registration pool.
                other = folder/'other'
                shutil.copytree(new/'overlay', other/'overlay')
                (other/'overlay'/DECKS).write_bytes(b'different decks')
                plan.cloud_queue.build(other, [dict(j, inputs=[TRIAL]) for j in plan.jobs(base['jobs'])],
                                       plan.expected_files(files), other/'overlay/bun')
                (other/'lanes.json').write_bytes((new/'lanes.json').read_bytes())
                (other/'jobs.json').write_bytes(plan.windows_json(plan.read_plan(other)[0]))
                with self.assertRaisesRegex(ValueError, 'Changed E383'):
                    plan.verify_inputs(other, base, files)


if __name__ == '__main__':
    unittest.main()
