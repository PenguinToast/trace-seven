"""E1276. Compare both five-marker restarts to uninterrupted CPU trials."""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from checkpoint_window import regular, require
from forecast_rehearsal import pair, workers
import queue_sequence
import sequence_plan as plan


def histories(folder, job):
    first = []
    for lane in plan.LANES:
        for i in range(4):
            key = Path(job['outputs'][0])/lane/f'{i:04d}.ready.json'
            a, b = [json.loads(regular(folder/run/key).read_bytes()) for run in ('full', 'resumed')]
            labels = a['log'][-1]['future_labels']
            require(labels == b['log'][-1]['future_labels'], 'Changed order targets on restart')
            if not i:
                first.append(labels)
    queue_sequence.match_opening(*first)


def rehearse(slots):
    exe = regular(Path(__file__).resolve().parents[1]/'rust/target/release/trace7-sim.exe').resolve(strict=True)
    with exe.open('rb') as f:
        require(file_digest(f, 'sha256').hexdigest() ==
                '932476e76a13e91887078f55fcdb36592c222d44fcd81fb40a2b310ebdb84737', 'Changed Windows actor')
    sealed, course, _ = plan._sealed(plan.TARGET)
    frozen = workers(plan.TARGET, sealed['launch'])
    for slot in slots:
        with TemporaryDirectory(dir=Path('.neural').resolve()) as folder:
            pair(plan, course, plan.TARGET, Path(folder), exe, slot, frozen, 5, worker=queue_sequence)
            histories(Path(folder), plan.jobs()[slot])


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--slot', type=int, choices=(0, 1))
    args = cli.parse_args()
    rehearse(range(2) if args.slot is None else [args.slot])
