"""Verify paired E442 actor measurements before computing any warm rates."""
import argparse
import json
import math
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_cuda as trial
import actor_cuda_plan as plan
from dual_report import require
import index_replicates as index


# Independent E436 CPU replay over complete E398 tapes, including the tail.
TIMED = (
    dict(frames=1182, observations=165752, choices=145541, full=144, tail=589, dynamic=20,
         graphs=17, upload=1786510760, readback=152696660),
    dict(frames=1151, observations=167950, choices=147275, full=124, tail=538, dynamic=0,
         graphs=17, upload=1804445656, readback=153159020),
)
DRAWS = ('9cbefc8a9760817abb62ddce162cdca23ac97d5cedf0d0c7340236897c422d5d',
         '8421d02a9732e6535b701e1e9a1de6bcd20faa0dc38d71f4e25d83e521b80fa8')


def positive(value):
    return type(value) in (float, int) and math.isfinite(value) and value > 0


def verify(slot, records):
    head, setup, *rest = records
    audit, layout, timed = head['audit'], head['layout'], TIMED[slot]
    label = trial.TAPES[slot]
    require(positive(audit['seconds']) and audit == dict(
        seconds=audit['seconds'], workload=(trial.DATA/(label+'.json')).as_posix(), games=432,
        complete=432, steps=(328237, 331042)[slot], rows=timed['observations'], recovered=0,
        unsupported=[], mismatched=[], regressions=[]), 'Incomplete or changed actor replay')
    require(positive(layout['guard_s']) and layout == dict(trial.EXPECTED[slot], guard_s=layout['guard_s'])
            and head == dict(experiment='E442', slot=slot, device='cuda', precision='bf16',
                             checkpoint=trial.CHECKPOINT, simulator=trial.SIM, seed=trial.SEEDS[slot],
                             schedule=label[:-2]+'/0/0', archived_answers=DRAWS[slot], repeats=4,
                             timed=timed, audit=audit, layout=layout), 'Changed precision, schedule or draws')
    if not rest:
        require(setup['status'] == 'rejected' and setup['reasons'] == ['device_proof']
                and re.fullmatch(r'cuda torch\.(float32|bfloat16) slots=\d+ fan=\d+ '
                                 r'(forward|backward|upstream): \d+ unequal, \d+ sign differences, max error \S+',
                                 setup['comparison']), 'Unrecognized device failure')
        return setup
    require(setup['preflight'] == dict(ordered=8, fallback=4) and positive(setup['setup_s']),
            'Missing or invalid CUDA preflight')
    return measurements(slot, rest[:-1], rest[-1])


def measurements(slot, rows, final):
    layout, timed = trial.EXPECTED[slot], TIMED[slot]
    require(2 <= len(rows) <= 10 and len(rows)%2 == 0, 'Incomplete timing pairs')
    end = 0
    for j, row in enumerate(rows):
        i = j//2
        require(row['iteration'] == i and row['mode'] == trial.order(slot, i)[j%2]
                and all(positive(row[k]) for k in ('unix_start', 'unix_end', 'wall_s', 'pack_s'))
                and end <= row['unix_start'] and row['unix_end']-row['unix_start']+.005 >= row['wall_s']
                and all(type(row[k]) is int for k in ('before_bytes', 'peak_bytes', 'reserved_bytes'))
                and 0 < row['before_bytes'] <= row['peak_bytes'] <= row['reserved_bytes'] <= 24 << 30,
                'Wrong order, invalid time or missing memory usage')
        end = row['unix_end']
        trial.check_trial(row, timed, layout['ordered'])
        if j%2:
            reasons = trial.parity(rows[:j+1], DRAWS[slot])
            if reasons:
                require(j+1 == len(rows) and final == dict(status='rejected', reasons=reasons, pairs=i+1),
                        'Reported performance after a mismatch')
                return final
    require(len(rows) == 10 and final == dict(status='passed', reasons=[], pairs=5), 'Missing warm pair')
    arms = {}
    for mode in ('stock', 'links'):
        cold, *warm = (r for r in rows if r['mode'] == mode)
        seconds = sum(r['wall_s'] for r in warm)
        arms[mode] = dict(warm_s=seconds, cold_s=cold['wall_s'], pack_s=sum(r['pack_s'] for r in warm),
                          guard_s=sum(r.get('guard_s', 0) for r in warm),
                          observations_s=4*timed['observations']/seconds, voluntary_s=4*timed['choices']/seconds,
                          peak_bytes=max(r['peak_bytes'] for r in warm),
                          peak_delta_bytes=max(r['peak_bytes']-r['before_bytes'] for r in warm))
    return dict(status='passed', timed=timed, arms=arms,
                speedup=arms['stock']['warm_s']/arms['links']['warm_s'])


def report(attempt):
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Wrong actor campaign')
    pins = plan.build(check=True)
    names = [job['name'] for job in plan.jobs()[0]]
    receipts = index.receipts(attempt/'campaign.log', attempt, pins['launch'], names)
    devices = []
    for slot, name in enumerate(names):
        result = verify(slot, index.records(attempt, name, receipts[name]))
        devices.append(dict(name=name, slot=slot, archive=receipts[name], **result))
    return dict(pins=pins, devices=devices,
                note='Repeated actor forward and readback over fixed frames. No training. '
                     'Both graph sets share a process. Memory includes previously captured graphs.')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('attempt', type=Path)
    print(json.dumps(report(p.parse_args().attempt), indent=2, allow_nan=False))
