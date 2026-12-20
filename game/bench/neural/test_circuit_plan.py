"""An E851 readback must authenticate each parent and the comparison design."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import circuit_plan as plan
from circuit_parents import canonical, digest, LANES


def origins():
    learners = {}
    for job in plan.SEEDS:
        source = 'frontier-'+job[-1]
        pair = learners[job] = {}
        for slot, lane in enumerate(LANES):
            seed = plan.source.SEEDS[source][slot]
            work = plan.source.WORKLOADS[f'{source}-{slot}']
            origin = plan.source.adapter.assignment(seed, lane, work)
            pair[lane] = dict(job=source, lane=slot, seed=seed, workload=work, origin=origin, update=40,
                              adam_steps=origin['parent']['adam_steps']+slot+1, archive=digest(source.encode()),
                              worker=plan.parents.WORKER, initial=origin['parent']['checkpoint'],
                              checkpoint=digest((source+lane).encode()))
    return dict(version=1, updates=240, plan=plan.source.PLAN, launch=plan.source.LAUNCH,
                report=digest(b'synthetic terminal report'), parents=learners)


class CircuitPlan(unittest.TestCase):
    def test_both_origins_bound_to_sealed_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)/plan.TARGET.name
            root.mkdir()
            origin = origins()
            raw = canonical(origin)
            (root/'origins.json').write_bytes(raw)
            pins = plan.scripts(raw)
            files = {plan.PREFIX+k: v for k, v in pins.items()}
            files.update({plan.EXE: plan.SIM, plan.TABLE: plan.registration.TABLE, plan.PAST: plan.PAST_SHA,
                          plan.PREFIX+'circuit_pins.json': digest(canonical(pins)),
                          plan.PREFIX+'inference.py':
                          '3a6c702910c0a1748eb83dd803489d73ac23d9dbef9b1307540485d3d69770f9'})
            files.update({path: origin['parents'][job][lane]['checkpoint'] for job, lane, path in plan.paths()})
            (root/'inputs.tar.gz').write_bytes(b'fixture')
            (root/'files.json').write_bytes(json.dumps(files, sort_keys=True).encode())
            spec = dict(jobs=plan.jobs(), inputs=digest(b'fixture'))
            lanes = [[k] for k in plan.SEEDS]
            (root/'jobs.json').write_bytes(plan.windows_json(spec))
            (root/'lanes.json').write_bytes(plan.windows_json(lanes))
            payload = [None, None, *map(Path, plan.WORKERS)]
            with (patch.object(plan.dual_queue, 'plan', return_value=(None, 'test', payload)),
                  patch.multiple(plan, PLAN=plan.fingerprint([spec, lanes, files]), LAUNCH='test')):
                self.assertEqual(plan.course(root).parents, origin['parents'])
                self.assertEqual(plan.script_pins(root), pins)
                # An internally valid ancestry document still needs the exact
                # warm_rate binding from this launch.
                (root/'origins.json').write_bytes(canonical(dict(origin, report=digest(b'different'))))
                with self.assertRaisesRegex(ValueError, 'handoff'):
                    plan.course(root)
                (root/'origins.json').write_bytes(raw)
                files['.neural/study/circuit-b/lane1.pt'] = files['.neural/study/circuit-b/parent.pt']
                (root/'files.json').write_bytes(json.dumps(files, sort_keys=True).encode())
                with self.assertRaisesRegex(ValueError, 'handoff'):
                    plan.course(root)


if __name__ == '__main__':
    unittest.main()
