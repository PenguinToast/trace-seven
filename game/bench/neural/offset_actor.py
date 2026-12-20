"""E822. Replay both E726 policies through the indexed and padded actors.

Run offset_actor.py a and b from game/ with E819 libraries. The original
simulator and saved choices build a fixed input stream once. Every measured
move is then sampled afresh. No training, new games or confirmation.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import random
from statistics import median
import sys

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from actor_guard import Guard
from actor_speed import OrderedForward, links
from arena import _sample
from dual_report import require
from frame_offsets import capture, Index, trial
from frame_scatter import Captured, Layout
from inference import bucket
from local_delivery import ordered
from model import load
from native import COMPACT, SEATS
from offset_scatter import Compact
import runner_trial


class Actor(OrderedForward):
    def __init__(self, net):
        super().__init__(net, 432)
        self.layouts = {}

    def reset(self, seed, schedule):
        self.generators = {(i, side): random.Random(json.dumps([seed, schedule, i, side]))
                           for i in range(432) for side in SEATS}
        self.behavior = sha256()
        self.model._catalog = None
        self._history.zero_()
        self.fallback = 0
        torch.cuda.synchronize()

    def decide(self, driver, packet, stats, index):
        n, b, a, peak, _ = stats
        key = bucket(n, b, a, compact=True)
        if key is None or peak >= links.WIDE:
            # Both implementations keep the same ordinary fallback.
            batch = [dict(i=i, side=SEATS[COMPACT.unpack_from(row)[4]], row=row)
                     for i, row in driver._unhashed]
            self.fallback += n
            logits, values, hidden, _ = self.step(batch, bf16=True)
        else:
            if key not in self.layouts:
                layout = (Compact if index is not None else Layout)(key, self._history)
                self.layouts[key] = Captured(self.model, layout)
            entry = self.layouts[key]
            entry.layout.upload(packet, n, b, a)
            logits, values, hidden = entry.launch(self, n, a)
        scores = torch.cat((logits.float().log_softmax(-1), values[:, None], hidden), 1)
        seats = [(i, SEATS[COMPACT.unpack_from(row)[4]]) for i, row in driver._unhashed]
        driver.drain_hashes()
        output = scores.cpu().numpy()
        self.behavior.update(np.asarray(output.shape, dtype='<i8'))
        self.behavior.update(output)
        return _sample(output[:, :a], seats, self.generators)


@torch.inference_mode()
def main(arm):
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    plan = runner_trial.plan()
    checkpoint = plan.parents[arm]
    require(sha256(checkpoint.read_bytes()).hexdigest() == plan.fingerprints[arm], 'Changed parent')
    schema = torch.load(checkpoint, map_location='cpu', weights_only=True)['schema']
    model, state = load(checkpoint, schema, 'cuda')
    model.eval()
    require(state['metadata']['teacher_free'] is True and model.width == 192 and model.linked,
            'Expected linked teacher-free E726 parent')
    del state
    tape = capture(arm)
    guard = Guard(Path('.neural/guard-e497/actor_guard.dll'))
    actors = dict(padded=Actor(model), indexed=Actor(model))
    index = Index(Path('.neural/frame_offsets.dll'), 432, 384)
    evidence = None
    timings = {k: [] for k in actors}
    for i, mode in enumerate('ababba' if arm == 'a' else 'babaab'):
        tag = 'padded' if mode == 'a' else 'indexed'
        actor = actors[tag]
        actor.reset(plan.seeds[arm], tape[0]['seed'])
        r = trial(tape, guard, index if tag == 'indexed' else None, actor=actor)
        actor.behavior.update(actor._history.cpu().numpy())
        signature = [r['routing'], actor.behavior.hexdigest(), actor.fallback]
        evidence = evidence or signature
        require(signature == evidence, 'Changed shape, scores, values, GRU or dispatch')
        print(json.dumps(dict(arm=arm, actor=tag, warmup=i < 2, behavior=signature[1],
                              fallback=actor.fallback, **r)), flush=True)
        if i >= 2:
            timings[tag].append(r)
    print(json.dumps({k: {m: median(r[m] for r in rows) for m in ('prepare', 'wall', 'cpu')}
                      for k, rows in timings.items()}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arm', choices=['a', 'b'])
    args = parser.parse_args()
    with device_lock(), ordered():
        main(args.arm)
