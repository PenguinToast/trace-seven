"""E964. Compare descriptor carry, serial E917 and one Rust job during credit.

From the operator game directory on the Windows desktop:
python -IB PATH/credit_replay.py E849_ATTEMPT
All descendants inherit the four efficiency CPUs. Use no artificial frame
delay. Replay authenticated recorded choices with synthetic policy output.
Timing excludes simulator capture, table fingerprints, live audit and PPO.
"""
import argparse
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import mean
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import peak_fusion as fusion
from stream_fixture import require


def concurrent(replay, frames, results, gold, builder):
    """Use the exact E856 control loop, substituting only the stage hooks."""
    from credit_stage import Flight
    from descriptor_carry import Update
    calculate = replay.native._prepare_credit
    update = verified = maximum = None

    def credit(actual, histories, *args, **kw):
        nonlocal verified
        require(actual is results and verified is None, 'Unexpected credit')
        flight.submit(update.storage, results, histories)
        outcome = calculate(actual, histories, *args, **kw)
        seqs, masks, rollout, behavior, count, _ = outcome
        # Capture already checked every choice, winner and observation
        # digest against TS. Recheck the E854 replay before attaching.
        require(not masks and count == gold['choices'] and rollout.hexdigest() == gold['rollout']
                and behavior.hexdigest() == gold['behavior'], 'Provisional replay changed')
        verified = seqs
        return outcome

    class Candidate(Update):
        def __init__(self, carry):
            nonlocal update, flight
            require(carry and update is None, 'Expected a single primary')
            super().__init__(carry)
            update = self
            flight = stack.enter_context(Flight(builder))

        def stage(self, ordinary, sequences, spec, device, library):
            nonlocal maximum
            require(self is update and device == 'cpu' and self.pending is None and not self.staged
                    and not self.receipt['fallback'] and sequences is verified, 'Unverified credit')
            layout = flight.admit(sequences, spec, verified=True)
            maximum = layout.cache.ordered_peaks
            self.storage = None
            self.staged = True
            return layout

    flight = None
    with (ExitStack() as stack, patch.object(replay.descriptor_carry, 'Update', Candidate),
          patch.object(replay.native, '_prepare_credit', credit), patch.object(replay, 'peaks', lambda s: maximum)):
        proof, times = replay.trial(frames, results, False, 0, 'cpu')
    require(flight.closed and flight.future is None and flight.frames is None, 'Leaked host stage')
    return proof, dict(times, **flight.timing)


def compare(attempt, library, pin):
    import torch
    torch.set_num_threads(1)
    import completed_replay as replay
    import fused_replay
    from credit_stage import Builder
    require(not torch.cuda.is_available(), 'Expected CPU only')
    builder = Builder(library, pin)
    fusion.probe(library)
    for tape, order in (('a', 'CFXXFC'), ('b', 'XFCCFX')):
        frames, results = replay.capture(attempt, tape)
        gold = replay.EXPECTED[tape]
        require(len(frames) == gold['frames']+1 and not frames[-1][3]
                and [r['i'] for r in results] == list(range(432))
                and sum(r['steps']-r['forced_passes'] for r in results) == gold['rows'], 'Wrong E849 tape')

        def trial(arm):
            if arm == 'C':
                proof, times = replay.trial(frames, results, False, 0, 'cpu')
            elif arm == 'F':
                proof, times = fused_replay.fused_trial(replay, frames, results, 0, library)
            else:
                require(arm == 'X', 'Unknown arm')
                proof, times = concurrent(replay, frames, results, gold, builder)
            require(proof == gold, 'Wrong PPO table or replay evidence: '+str(proof))
            return times

        for arm in order[:3]:
            trial(arm)
        print(json.dumps(dict(tape=tape, warm=True, library=pin, **gold)), flush=True)
        trials = []
        for arm in order:
            row = dict(tape=tape, mode=arm, **trial(arm))
            trials.append(row)
            print(json.dumps(row, allow_nan=False), flush=True)
        fields = ('record', 'credit', 'stage', 'total', 'cpu')
        means = {arm: {k: mean(r[k] for r in trials if r['mode'] == arm) for k in fields} for arm in 'CFX'}
        print(json.dumps(dict(tape=tape, means=means), allow_nan=False), flush=True)
        del frames, results


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    args = parser.parse_args()
    os.environ.update(CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1',
                      MKL_NUM_THREADS='1', RAYON_NUM_THREADS='1', TRACE7_POLICY_THREADS='1')
    from circuit_panels import place_scorer
    print(place_scorer(0xf0000), flush=True)
    with TemporaryDirectory(prefix='e964-') as tmp:
        path = fusion.build(Path(tmp).resolve()/'candidate', True)
        pin = sha256(path.read_bytes()).hexdigest()
        # Close the child and release both DLLs before removing the private build.
        worker = """import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
from circuit_panels import place_scorer
assert place_scorer(0xf0000)['original'] == 0xf0000
from credit_replay import compare
compare(Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4])"""
        subprocess.run([sys.executable, '-IB', '-c', worker, fusion.HERE,
                        args.attempt.resolve(strict=True), path, pin], check=True)
