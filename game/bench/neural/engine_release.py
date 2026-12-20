"""Read back the E678 Windows simulator check, without starting another game.

From game/ run python -IB bench/neural/engine_release.py. The original
native_replay log reports counts per file and a terminal executable hash.
It did not sign the input files. The evidence pin below freezes the files
at readback, including the checkpoint hashes from the training reports.
Only final TypeScript-checked choices count, including accepted repairs.
"""
from hashlib import sha256
import json
import math
from pathlib import Path, PureWindowsPath
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from stream_fixture import require


EXE = Path('.neural/engine-e678/trace7-sim.exe')
EXE_SHA256 = '824d300c73926bee5b4ae953ee757d02ba99606f70158ee7821ad15371307f8f'
LOG_SHA256 = 'b242f2bf3233f33103848d309b55996ea15d3e524e2e5891905aafcb2e0c59ee'
EVIDENCE = 'b49af982ac7a2eb95af70c8a40c4dab26ef59ef4c6a30ec62759bf61cb973af6'


def lanes(root):
    import actor_exchange
    import triple_training
    for group, log in [('pair-e670', 'paired670.log'), ('entropy-e672', 'entropy672.log')]:
        stats = json.loads((root/'exchange-e667'/log).read_bytes())['total']['learners']
        for arm in 'ab':
            yield root/group/'graph'/(arm+'-graph'), stats[arm], dict(
                workload=actor_exchange.PINS, seeds=actor_exchange.SEEDS, iterations=12,
                zero_entropy=group == 'entropy-e672')
    triple = root/'triple-e676'
    for name in ('control', 'low', 'high'):
        for arm in 'ab':
            stats = json.loads((triple/(arm+'.log')).read_bytes())['learners'][name]
            yield triple/name/(arm+'-graph'), stats, dict(
                workload=triple_training.PINS, seeds=triple_training.SEEDS, iterations=8,
                kl=triple_training.PENALTY[name], gpu_csv=triple/arm/'gpu.csv')


def check_round(path, row, seen):
    from span_transcripts import accepted
    audit = json.loads(path.with_suffix('.audit.json').read_bytes())
    final = list(accepted(audit, 432))
    repaired, disputed = audit['replayed'], audit['disputed']
    require(all(len(set(ids)) == len(ids) and all(type(i) is int and 0 <= i < 432 for i in ids)
                for ids in (repaired, disputed)) and set(disputed) <= set(repaired), 'Bad replacement IDs')
    steps = sum(s for _, _, s, _ in final)
    rows = sum(s-p for _, _, s, p in final)
    require(PureWindowsPath(row['workload']).as_posix() == path.as_posix()
            and row['games'] == row['complete'] == 432 and row['recovered'] == len(repaired)
            and row['steps'] == steps and row['rows'] == rows and 0 < row['seconds'] < math.inf
            and row['unsupported'] == row['mismatched'] == row['regressions'] == [],
            f'Incomplete or incorrect replay of {path}')
    seen.update(digest for digest, *_ in final)


def report():
    import encoder_matched
    log = (EXE.parent/'replay.jsonl').read_bytes()
    records = [json.loads(line) for line in log.splitlines()]
    require(len(records) == 97 and encoder_matched.digest(EXE) == EXE_SHA256, 'Wrong build or replay count')
    terminal = records.pop()
    totals = dict(games=0, complete=0, steps=0, rows=0, recovered=0, seconds=0.)
    evidence, seen = sha256(), set()
    n = 0
    for folder, saved, settings in lanes(Path('.neural')):
        # Matches each audit to the checkpoint resume record, workload, parent,
        # rollout and behavior hashes, plus the final choice lengths per deal.
        stats, _, _ = encoder_matched.result(folder, concurrent_s=saved['wall_s'], **settings)
        require(all(v == saved[k] for k, v in stats.items()), 'Changed training evidence')
        for i, checkpoint in enumerate(stats['checkpoints']):
            path = folder/f'{i:04d}.json'
            row = records[n]
            check_round(path, row, seen)
            for ext in ('.json', '.choices.json', '.audit.json'):
                evidence.update(sha256(path.with_suffix(ext).read_bytes()).digest())
            evidence.update(bytes.fromhex(checkpoint))
            for key in totals:
                totals[key] += row[key]
            n += 1
    require(n == len(records) and evidence.hexdigest() == EVIDENCE, 'Changed archived replay inputs')
    require(terminal == dict(exe_sha256=EXE_SHA256, unsupported=0, mismatched=0, regressions=0, **totals)
            and sha256(log).hexdigest() == LOG_SHA256, 'Changed terminal or timing records')
    return dict(**terminal, rounds=n, distinct_transcripts=len(seen),
                replay_rows_s=totals['rows']/totals['seconds'], replay_steps_s=totals['steps']/totals['seconds'])


if __name__ == '__main__':
    print(json.dumps(report(), allow_nan=False))
