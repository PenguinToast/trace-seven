"""E830. Compare indexed stock captures with E828's original actions and PPO tensors.

Run from game/ with the local E828 environment. No optimizer, model save or
new training data. The historical prefix, if any, is on the driver side.
"""
import json
from pathlib import Path
import sys

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from actor_exchange import device_lock
from compact_packet import require
import natural_branch as source
import native
from stock_upload import upload


def check(kind, schedule, streams):
    expected, audit = source.read_arm(kind)
    sim, choices, _ = schedule
    net, args = source.configure(sim, source.ROOT/kind)
    require(source.fingerprint(net.state_dict()) == expected['initial'], 'Unexpected policy')
    branch = source.Branch(streams if kind == 'mixed' else {}, choices)
    sim.defer_hashes = True
    with upload(vars(native), Path('.neural/frame_offsets.dll')) as active:
        checked, histories = source.collect(sim, branch, net, args)
        coverage = active.finish()
    require(checked == audit and source.evidence_hash(checked, sim.trace) == expected['evidence'],
            'Changed decisions or outcomes')
    _, metrics = source.admit(branch, checked, histories)
    require(metrics == expected['metrics'] and branch.signature() == expected['roots']
            and coverage['indexed'] > 0 and coverage['rows'] == expected['prefix_rows']+metrics['observations'],
            'Changed PPO input or missing coverage')
    return dict(kind=kind, decisions=metrics['choices'], audited=len(checked), **coverage)


def main():
    torch.set_num_threads(2)
    torch.use_deterministic_algorithms(True)
    torch.set_float32_matmul_precision('high')
    streams = {}
    def keep(side):
        return lambda i, rows: streams.__setitem__((i, side), rows)
    roots = source.prefix.recover(source.ARM, corp=keep('corp'), runner=keep('runner'))
    require(roots['prefix_sha256'] == source.ROOTS, 'Changed prefix')
    schedules = {k: source.prefix._load(source.ARM) for k in ('mixed', 'ordinary')}
    for kind, schedule in schedules.items():
        print(json.dumps(check(kind, schedule, streams)), flush=True)
        torch.cuda.empty_cache()


if __name__ == '__main__':
    with device_lock():
        main()
