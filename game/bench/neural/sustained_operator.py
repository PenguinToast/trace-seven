"""Build and verify unchanged continuations without patching earlier courses.

The caller provides a module with the small set of signed course inputs.
All generated closures are local to that module. Operators still need
the original predecessor and an explicit plan and launch allowlist.
"""
from dataclasses import replace
from functools import partial
import re
from types import SimpleNamespace

import credit_live_plan as stage
import relay_plan as source
from relay_plan import require
from span_window import _bind


def assembly(plan):
    w = plan.worker
    jobs = _bind(source.jobs, job=w.job, SEEDS=w.SEEDS, EXE=w.EXE)
    paths = _bind(source.paths, SEEDS=w.SEEDS)
    overlay = _bind(stage.overlay, parent_plan=plan.predecessor, parents=plan.parents, BINARY=plan.BINARY,
                    SIM=w.SIM, EXE=w.EXE, paths=paths, scripts=w.scripts, registration=plan.registration,
                    adapter=plan.adapter, MODULES=w.MODULES, referee=plan.referee)
    read_course = _bind(source._read_course, TARGET=plan.TARGET, jobs=jobs, SEEDS=w.SEEDS, WORKERS=plan.WORKERS,
                        adapter=plan.adapter, scripts=w.scripts, paths=paths, parents=plan.parents, EXE=w.EXE,
                        SIM=w.SIM, registration=plan.registration, REFERENCE=plan.REFERENCE)
    inputs = _bind(source._read, _read_course=read_course)
    read = _bind(stage._read, _read_inputs=inputs, referee=plan.referee)
    assemble = _bind(source.assemble, SEEDS=w.SEEDS, overlay=overlay, jobs=jobs, _read=read)
    check = _bind(source.verify, REFERENCE=plan.REFERENCE, registration=plan.registration,
                  REGISTRATIONS=plan.REGISTRATIONS, WORKLOADS=w.WORKLOADS, __name__=plan.__name__)
    verify = _bind(stage.verify, referee=plan.referee, _verify=check)

    def sealed(root):
        result, course, pins = read(root)
        require(plan.PLAN and plan.LAUNCH and (result['plan'], result['launch']) == (plan.PLAN, plan.LAUNCH)
                and result['origins'] == plan.adapter.PARENTS, 'Unverified continuation or source optimizers')
        return result, course, pins

    build = _bind(source.build, TARGET=plan.TARGET, parents=plan.parents, assemble=assemble, _read=read,
                  _sealed=sealed, verify=verify)
    return SimpleNamespace(jobs=jobs, paths=paths, assemble=assemble, verify=verify, build=build,
                           sealed=sealed, course=_bind(stage.course, _sealed=sealed),
                           script_pins=_bind(stage.script_pins, _sealed=sealed))


def rehearsal(plan, window):
    import circuit_rehearsal as circuit
    import credit_live_rehearsal as prior
    import stride_rehearsal
    fixture = _bind(stride_rehearsal.fixture, plan=plan, source_plan=plan.predecessor)
    pack = _bind(circuit.pack, windows=window)
    resume = _bind(circuit.resume, plan=plan, pack=pack, run=prior.run)
    compare = _bind(circuit.compare, circuit_gate=plan.worker)
    ages = _bind(prior.ages, credit_rule=plan.adapter, worker=plan.worker)
    pair = _bind(prior.pair, plan=plan, credit_rule=plan.adapter, pack=pack, resume=resume,
                 compare=compare, ages=ages)
    return _bind(prior.rehearse, plan=plan, credit_rule=plan.adapter, fixture=fixture, pair=pair)


def readers(plan, window, root, seeds):
    import circuit_results as prior
    from sweep_compare import compare

    def protocol():
        require(plan.TARGET.name == root and (plan.ROUNDS, plan.MID) == (240, 120)
                and tuple(plan.SEEDS) == plan.worker.CROSSOVER.jobs == window.NAMES == tuple(seeds)
                and plan.SEEDS == seeds and len(seeds) == 2
                and set(plan.WORKLOADS) == {f'{job}-{j}' for job in seeds for j in (0, 1)}
                and len(set(plan.WORKLOADS.values())) == 4
                and all(re.fullmatch('[0-9a-f]{64}', pin or '') for pin in (plan.PLAN, plan.LAUNCH)),
                'Unsealed continuation inputs')
        return replace(prior.HORIZON, root=root, key='sample', exe=plan.EXE, rounds=plan.ROUNDS,
                       arms={lane: {} for lane in plan.adapter.LANES}, seeds=plan.SEEDS,
                       manifest=plan.PLAN, launch=plan.LAUNCH, reference=plan.REFERENCE)

    inputs = _bind(prior._inputs, plan=plan, protocol=protocol)
    review = _bind(prior._review, plan=plan, WORKLOADS=plan.WORKLOADS, SEEDS=plan.SEEDS, worker=plan.worker)
    progress = _bind(prior.progress, _inputs=inputs, _review=review)
    training = _bind(prior._training, protocol=protocol)
    device = partial(_bind(prior._device, window=window, _review=review, worker=plan.worker, _training=training,
                           plan=plan), compare=True)
    checked = _bind(prior.report, _inputs=inputs, protocol=protocol, _device=device)

    def report(attempt, controller=None):
        result = checked(attempt, controller)
        blocks = [device.pop('blocks') for device in result['devices']]
        result['verifier'] = compare(blocks) if result['pooled'] is not None else None
        return result

    # The independent archive reader and scoring panels must call the
    # identical bound functions used to construct the primary report.
    return SimpleNamespace(protocol=protocol, progress=progress, report=report, inputs=inputs,
                           review=review, training=training, device=device, checked=checked)
