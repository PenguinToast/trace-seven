"""E886. Offline Linux capacity of the two E884 arms under the frozen StreamAudit.

Run python3 -IB bench/neural/persistent_load.py from game/. Replays the exact
accepted tapes, including the two accepted repairs. Saturates the verifier
queue with complete deals, so these rates exclude simulation and learning.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from time import perf_counter, process_time, time_ns

sys.path.insert(0, str(Path(__file__).resolve().parent))
import persistent_inputs as stage
from persistent_inputs import encoded, require
from persistent_probe import BUN, PINS

FROZEN = stage.INPUT/'bench/neural'
WIDTH = 12
GAMES = 432
SOURCE = '86bbf15ead43678db75fa7a50cb6843f25a9cedcade19cec1188c4f6c51e2004'
MODULES = {'native_audit': 'f9be811774b9c6d4906aff593014d41278b0fdc7d1c527ad1691132d169710ff',
           'collect': 'de297897ea5f67cd4c7eeaf77082089d90691e3f3871300de8cd87d1efa267f1'}
RUNTIME = '10702245766b225e70bbf6235fd6b47214fd94b4760d00ffaed8ab0df57ac235'
# E882 independent reference. Steps, packed decisions, candidate labels.
TOTALS = {'a': (359410, 189219, 3209701), 'b': (373986, 197950, 3345089)}
WARM = [('a', 'ordinary'), ('b', 'direct')]
TIMED = [('a', 'ordinary'), ('a', 'direct'), ('b', 'direct'), ('b', 'ordinary')]
COUNTERS = ('checked', 'eligible', 'direct', 'focus', 'access', 'labels', 'rendered', 'cpuUs')


def checked_file(path, pin):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == pin, 'Changed input '+str(path))
    return data


def tape(key):
    path = stage.INPUT.parent/(key+'.json')
    files = json.loads(checked_file(path.with_suffix('.ready.json'), PINS[key]))['files']

    def read(suffix):
        return json.loads(checked_file(path.with_suffix(suffix), files[suffix]))

    spec, choices, report = read('.json'), read('.choices.json'), read('.audit.json')
    reference = report['checked']
    steps, decisions, _ = TOTALS[key]
    require(spec['games'] == len(reference) == len(choices) == GAMES
            and sum(map(len, choices)) == decisions and sum(r['steps'] for r in reference) == steps
            and all(r['deal'] == i and r['steps'] == len(choices[i])+r['passes']
                    for i, r in enumerate(reference)), 'Unexpected reference counts')
    results = [dict(i=r['deal'], winner=r['winner'], steps=r['steps'], forced_passes=r['passes'])
               for r in reference]
    return path, results, choices, [r['digest'] for r in reference], encoded(reference)


def validate_seal(row, wanted, arm):
    require(isinstance(row, dict) and set(row) == {'sealed', 'arm', *COUNTERS}
            and all(type(v) is int and v >= 0 for k, v in row.items() if k != 'arm')
            and row['arm'] == arm and all(row[k] == v for k, v in wanted.items())
            and min(row[k] for k in ('cpuUs', 'checked', 'eligible', 'labels')) > 0
            and row['direct'] == (row['eligible'] if arm == 'direct' else 0)
            and row['rendered'] == (row['labels'] if arm == 'ordinary' else 0),
            'Unexpected seal, incomplete worker coverage or silent fallback')


def instrument(original):
    class Measured(original.StreamAudit):
        """Extend only the CLI generation barriers. Keep dispatch and finish intact."""

        def __init__(self, path, pool, arm):
            super().__init__(path, str(BUN), WIDTH, report_mismatch=True, session=pool)
            require(self.command[-3:] == [stage.INPUT/stage.SCRIPT, '--persistent', '--report-mismatch']
                    and self.width == WIDTH, 'Unexpected persistent command')
            self.command[-3] = stage.ROOT/'source'/stage.SCRIPT
            self.arm = arm
            self.seals = []

        def _barrier(self, request, expected):
            if 'open' in request:
                return super()._barrier(dict(request, arm=self.arm),
                                        lambda p: dict(expected(p), arm=self.arm))
            require(set(request) == {'seal'}, 'Unknown generation barrier')
            futures = [(p, self._pool.submit(original._exchange, p, request)) for p in self._processes]
            for proc, reply in futures:
                row = reply.result(timeout=120)
                validate_seal(row, expected(proc), self.arm)
                self.seals.append(row)

    return Measured


def reject(disputed):
    raise ValueError(f'Previously accepted games disputed: {sorted(disputed)}')


def replay(measured, pool, inputs, key, arm, warm, generation, coverage):
    path, results, choices, digests, reference = inputs
    cpu, start = process_time(), perf_counter()
    with measured(path, pool, arm) as audit:
        opened = perf_counter()
        for deal, decisions in enumerate(choices):
            audit.submit(deal, decisions)
        rows = audit.finish(results, choices, digests, repair=reject)
    wall, driver = perf_counter()-start, process_time()-cpu
    require(encoded(rows) == reference and len(audit.seals) == WIDTH
            and all(r['sealed'] == generation for r in audit.seals), 'Changed verdicts or pool')
    totals = {k: sum(row[k] for row in audit.seals) for k in COUNTERS}
    steps, decisions, labels = TOTALS[key]
    routes = {k: totals[k] for k in ('eligible', 'focus', 'access')}
    require(totals['checked'] == GAMES and sum(routes.values()) == decisions
            and totals['labels'] == labels and routes == coverage.setdefault(key, routes),
            'Inconsistent packed decisions, labels or routes')
    return dict(generation=generation, warm=warm, key=key, arm=arm, wall_s=wall, open_s=opened-start,
                worker_cpu_s=totals['cpuUs']/1e6, driver_cpu_s=driver, games_h=3600*GAMES/wall,
                steps=steps, decisions=decisions, verdict_sha256=sha256(reference).hexdigest(),
                totals=totals, workers=audit.seals)


def main():
    require(sys.platform == 'linux' and Path.cwd() == stage.GAME, 'Run under Linux from game/')
    require(stage.prepare(stage.ROOT, check=True)['source'] == SOURCE, 'Changed E884 candidate')
    checked_file(BUN, RUNTIME)
    require(subprocess.check_output([BUN, '--version']).strip() == b'1.4.4', 'Unexpected Bun')
    sys.path.insert(0, str(FROZEN))
    for name, pin in MODULES.items():
        checked_file(FROZEN/(name+'.py'), pin)
    import native_audit as original
    require(all(Path(sys.modules[k].__file__) == FROZEN/(k+'.py') for k in MODULES),
            'Loaded an unfrozen verifier')
    measured = instrument(original)
    tapes = {k: tape(k) for k in PINS}
    folder = stage.ROOT.parent/'audit-e886'
    folder.mkdir(exist_ok=True)
    require(folder.resolve(strict=True) == folder, 'Unexpected receipt path')
    target = folder/f'capacity-{time_ns()}.jsonl'
    print(target, flush=True)
    coverage = {}
    with target.open('xb') as out:
        def record(**values):
            out.write(encoded(values)+b'\n')
            out.flush()
            print(json.dumps({k: v for k, v in values.items() if k != 'workers'}), flush=True)

        record(source=SOURCE, modules=MODULES, runtime=RUNTIME, pins=PINS, width=WIDTH,
               cpus=len(os.sched_getaffinity(0)), warmup=WARM, timed=TIMED)
        with original.AuditWorkers() as pool:
            for i, (key, arm) in enumerate(WARM+TIMED, 1):
                record(**replay(measured, pool, tapes[key], key, arm, i <= len(WARM), i, coverage))
        record(complete=True, timed_games=GAMES*len(TIMED))


if __name__ == '__main__':
    main()
