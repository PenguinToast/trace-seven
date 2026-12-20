"""CPU-only probe launched inside the temporary package by stream_overlay."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np
import torch


def histories():
    from learning import Sequence, credit
    sequences = []
    with np.load('rows.npz', allow_pickle=False) as arrays:
        for i in range(len(arrays.files)):
            words = arrays['rows'+str(i)]
            rows, behavior = [], []
            while len(words):
                n = 52 + int(words[0])*33 + int(words[1])*36
                row, words = words[:n], words[n:]
                if len(row) != n or row[4] != i % 2:
                    raise ValueError('Bad seat fixture')
                rows.append(row)
                # Synthetic frozen behavior on the authenticated moves. Keep
                # nonzero history contents distinct between blocks and seats.
                hidden = np.full(192, i/10+len(rows)/1000, dtype=np.float32)
                behavior.append((-np.log(int(row[1])), .1, hidden))
            seq = Sequence(rows, int(rows[-1][3]), behavior)
            credit(seq, .8, .95)
            sequences.append(seq)
    return sequences


def prepare(sequences, spec, streamed):
    from resident import Resident
    import shared_epoch
    import stream_epoch
    config = SimpleNamespace(device='cpu', resident=True, pack_readout=False, epochs=2, stream_audit=True,
                             audit_workers=1, belief_mode='none', ppo_no_prefill=True, catalogue_padding=True,
                             length=16, batch=1024, profile=True, bucket=True, entropy=.003, kl_penalty=.2,
                             current_links=True, forced_passes=True, bf16=False)
    if streamed:
        table, worker = stream_epoch.prepare(config, sequences, spec, True, True)
    else:
        table = Resident(sequences, spec, 16, 'cpu', beliefs=False)
        worker = shared_epoch.prepare(config, table, True, True)
    return config, table, worker


def run(sequences, original, streamed):
    import native
    import shared_epoch
    import stream_epoch
    net = deepcopy(original)
    optimizer = native.native_optimizer(net, 3e-6)
    config, table, worker = prepare(sequences, net.spec, streamed)
    generator = np.random.default_rng(841)
    net.configure_indexing('padding')
    trace = []
    for _ in range(2):
        trace.append(worker.run(native.epoch, net, optimizer, sequences, config, generator, rl=True, resident=table))
        native.check_queued_state(net, optimizer)
    ordered, receipt = worker.finish()
    if receipt.pop('library') != (stream_epoch if streamed else shared_epoch).LIBRARIES['cpu']:
        raise ValueError('Wrong table builder')
    state = sha256()
    for key, tensor in net.state_dict().items():
        state.update(key.encode())
        state.update(tensor.detach().contiguous().numpy())
    for index, buffers in optimizer.state_dict()['state'].items():
        for k, tensor in buffers.items():
            state.update(f'{index}.{k}'.encode())
            state.update(tensor.detach().contiguous().numpy().tobytes())
    return dict(coverage=ordered, receipt=receipt, state=state.hexdigest(), passes=trace,
                shuffle=generator.bit_generator.state)


def timing(sequences, spec, arm):
    from compact_resident import compare
    from learning import batches
    from stream_fixture import require
    from time import perf_counter
    import gc
    require(len(sequences) == 864 and arm in ('a', 'b'), 'Expected a full E769 rotation')
    times = {'dense': [], 'stream': []}
    # Keep one pair for the exact readback after the timing window.
    keep = {}
    for i, mode in enumerate('abba' if arm == 'a' else 'baab'):
        gc.collect()
        start = perf_counter()
        _, cache, driver = prepare(sequences, spec, mode == 'b')
        times['stream' if mode == 'b' else 'dense'].append(perf_counter()-start)
        if i >= 2:
            keep[mode] = (driver.record, driver.plan.layout)
        del cache, driver
    (old, a), (new, b) = keep['a'], keep['b']
    require(old == new and a.counts == b.counts and np.array_equal(a.widths, b.widths),
            'Changed ordered peak or grouped counts')
    rng = np.random.default_rng(1201 if arm == 'a' else 1213)
    n = 0
    for _ in range(2):
        seen = []
        for blocks in batches(sequences, 16, 1024, rng, bucket=True):
            seen.extend(a.cache.index[id(s), i] for s, i in blocks)
            compare(a, b, blocks)
            n += 1
        require(sorted(seen) == list(range(len(a.cache.index))), 'Missing history')
    print(json.dumps(dict(arm=arm, seconds=times, batches=n, blocks=len(seen),
                          observations=old['observations'], peaks=old['peaks'])), flush=True)


def main(source):
    sys.path.insert(0, str(source))
    import native
    from model import load
    if Path(native.__file__).parent != source or torch.cuda.is_available():
        raise ValueError('Expected the isolated CPU learner')
    torch.set_num_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.utils.deterministic.fill_uninitialized_memory = False
    spec = torch.load('parent.pt', weights_only=True, map_location='cpu')['schema']
    model, _ = load('parent.pt', spec, 'cpu')
    seqs = histories()
    if len(sys.argv) == 3:
        return timing(seqs, spec, sys.argv[2])
    old = run(seqs, model, False)
    new = run(seqs, model, True)
    for k in old:
        if old[k] != new[k]:
            raise ValueError('Streamed PPO changed '+k)
    print(json.dumps(dict(observations=old['coverage']['observations'], peaks=old['coverage']['peaks'],
                          blocks=old['receipt']['blocks'], batches=[r['steps'] for r in old['receipt']['passes']],
                          state=old['state'])), flush=True)


if __name__ == '__main__':
    main(Path(sys.argv[1]))
