"""Authenticate a new four-stream fork of a completed, pinned course.

Re-use the original worker checks from the frozen Relay package without
modifying its global state. The operator verifies the complete report,
then reads only the four terminal checkpoint members. Never unpickle
an operator-side weight to discover ancestry.
"""
import json
from pathlib import Path
from types import FunctionType

import relay_parents as parent
from relay_parents import LANES, ROUNDS, canonical, digest, require


class Continuation:
    def __init__(self, *, plan, launch, inputs, manifest, worker, report, origins):
        self.pins = (plan, launch, inputs, manifest)
        self.worker, self.report = worker, report
        require(len(origins) == 2 and all(len(pair) == 2 for pair in origins.values())
                and len({pin for pair in origins.values() for pin in pair}) == 4
                and all(parent._hash(pin) for pin in (*self.pins, worker, report,
                        *(pin for pair in origins.values() for pin in pair))), 'Invalid source pins')
        self.origins = {job: tuple(pins) for job, pins in origins.items()}

        def verify(ok, message):
            require(ok, message.replace('E851', 'parent').replace('relay', 'continuation'))

        # Bind the five worker checks to an independent set of constants.
        # Their other dependencies are part of the existing signed worker.
        env = dict(vars(parent), PLAN=plan, LAUNCH=launch, ORIGINS=self.origins, require=verify)
        for fn in (parent._check, parent.decode, parent.admit, parent._extract, parent.restore):
            env[fn.__name__] = FunctionType(fn.__code__, env, fn.__name__, fn.__defaults__)
        self.decode, self.admit = env['decode'], env['admit']
        self._extract, self._restore = env['_extract'], env['restore']

    def restore(self, model, opt, state, args, record, seeds):
        job, lane = args.output.parent.name, args.output.name
        require(job in self.origins and lane in LANES and job in seeds
                and record['seed'] == seeds[job][LANES.index(lane)]
                and record['rate'] == record['parent']['rate'], 'Changed seed or inherited rate')
        self._restore(model, opt, state, args, record)

    def lineage(self, course, rule, job, lane):
        require(job in self.origins and lane in LANES and len(rule.SEEDS) == 2, 'Unknown assignment')
        source, slot = list(rule.SEEDS)[list(self.origins).index(job)], LANES.index(lane)
        seed, workload = rule.SEEDS[source][slot], rule.WORKLOADS[f'{source}-{slot}']
        origin = course.assignment(seed, lane, workload)
        start = origin['parent']
        result = dict(job=source, lane=slot, seed=seed, workload=workload, worker=self.worker, update=ROUNDS,
                      initial=start['checkpoint'], initial_steps=start['adam_steps'], rate=origin['rate'],
                      origin=digest(canonical(origin)))
        require(digest(canonical(result)) == self.origins[job][slot], 'Changed source lane')
        return result

    def seal(self, attempt, reader, rule, report_name):
        from checkpoint_window import regular
        from heads_replicates import receipts
        attempt = Path(attempt)
        study, root = reader.protocol(), reader.plan.TARGET
        require((study.manifest, study.launch) == self.pins[:2] and study.rounds == ROUNDS
                and attempt.resolve(strict=True) == attempt.absolute()
                and attempt.parent.resolve() == root.resolve(strict=True), 'Unexpected source package')
        hashes = receipts(attempt/'campaign.log', attempt, study=study)
        raw = regular(attempt/report_name).read_bytes()
        require(digest(raw) == self.report, 'Unreviewed terminal evidence')
        report = reader.report(attempt)
        signed, course, scripts = reader.plan._sealed(root)
        require(tuple(signed[k] for k in ('plan', 'launch', 'inputs', 'origins')) == self.pins
                and scripts['native.py'] == self.worker and report['games'] == 4*ROUNDS*432
                and canonical(report) == canonical(json.loads(raw)), 'Changed parent report or inputs')
        parents = {}
        for i, (job, device) in enumerate(zip(self.origins, report['devices'], strict=True)):
            name = list(rule.SEEDS)[i]
            require(device['slot'] == i and device['job'] == name and device['archive'] == hashes[name]
                    and set(device['training']) == set(device['endpoints']) == set(LANES)
                    and device['games'] == 2*ROUNDS*432, 'Changed parent device')
            pair = parents[job] = {}
            for lane in LANES:
                base = self.lineage(course, rule, job, lane)
                stats = device['training'][lane]
                require(stats['seed'] == base['seed'] and stats['parent'] == base['initial']
                        and stats['rate'] == base['rate'] and stats['updates'] == ROUNDS
                        and stats['games'] == ROUNDS*432 and stats['epochs'] == 2, 'Changed parent recipe')
                pair[lane] = dict(base, adam_steps=stats['steps'], archive=device['archive'],
                                  checkpoint=device['endpoints'][lane])
        data = canonical(dict(version=1, updates=ROUNDS, plan=study.manifest, launch=study.launch,
                              report=digest(canonical(report)), parents=parents))
        self.decode(data, digest(data))
        return data, {job: self._extract(attempt/(pair['lane0']['job']+'.tar.gz'), job, pair)
                      for job, pair in parents.items()}
