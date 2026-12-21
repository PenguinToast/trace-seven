"""E965. Exercise direct ownership on the actual Rust stream and pinned actor.

On Windows run -IB bench/neural/owned_replay.py a b from operator game/.
CPU host packets, no scored actions or CUDA. Every trial retains all rows
until the simulator exits and we rehash the recorded trajectory.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
from struct import iter_unpack
import subprocess
import sys
from time import perf_counter, process_time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from indexed_batch import frozen, reference as ref, require, seed


def verify(rows, answers, pending):
    require(len(rows) == len(answers) == len(pending), 'Wrong answer count')
    for row, pick in zip(rows, answers, strict=True):
        require(row[2] == -1 and row[3] == 0 and 0 <= pick < row[1], 'Stale or invalid action')


def trial(arm, owned, api, samples):
    from compact_packet import Hook
    from descriptor_carry import Frames
    from owned_transport import Transfer
    from stock_upload import Primary

    work, meta, tape, _ = samples
    spec = json.loads(work.read_bytes())
    require(ref.digest(work.read_bytes()) == meta['workload'] and ref.digest(ref.EXE.read_bytes()) == ref.BIN,
            'Actor or workload changed')
    kwargs = {k: spec.get(k, False) for k in ('live_ice', 'subroutines', 'captions', 'run_history',
                                              'corp_text', 'access_links', 'current_links')}
    agents = [dict(index=i, corp='net', runner='net') for i in range(432)]
    actor, storage = Primary(ref.LIBRARY), Frames()
    draws, packets, retention = (hashlib.sha256() for _ in range(3))
    final, generators = [], {}
    replies = [[x for x, in iter_unpack('<I', frame[-1])] for frame in tape]
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '2'
    tick = route = after = 0.
    cpu, start = process_time(), perf_counter()
    with subprocess.Popen([ref.EXE, 'shadow-policy', work], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, env=env) as process:
        try:
            d = actor.driver(api.Driver)(process, agents, 384, True, shadow=True, defer_hashes=True, **kwargs)
            channel = Transfer(d, actor) if owned else None
            actor.hook = Hook(actor.index, d, pinned=False)
            for (size, n, done, _, _, _), answers in zip(tape, replies, strict=True):
                before = perf_counter()
                reply = d.receive(0)
                tick += perf_counter()-before
                batch = reply['batch']
                final.extend(reply['results'])
                require(len(batch) == n and len(reply['results']) == done, 'Different dispatch')
                if not n:
                    break
                before = perf_counter()
                seed(((x['i'], x['side']) for x in batch), generators, spec['seed'])
                seats = api._decide(batch, {'net': None}, None, None, generators, True, {}, True, 1.,
                                    packed_rollout=True, drain_hashes=d.drain_hashes)
                require(actor.consume(batch)[0] == n, 'Wrong shape')
                route += perf_counter()-before
                before = perf_counter()
                d.drain_hashes()
                if channel:
                    rows = channel.retain(storage)
                else:
                    body = memoryview(batch[0]['row'].obj)
                    require(len(body) == size, 'Lost source frame')
                    rows = storage.retain(body[done*16:], actor.index.buf[:n])
                draws.update(api._draws(seats, generators).tobytes())
                after += perf_counter()-before
                verify(rows, answers, d.pending)
                # Simulate the same recorded choice mutation on both paths.
                # Device packets must retain the original sentinel. All
                # per-game observation hashes have already consumed it.
                for row, action in zip(rows, answers, strict=True):
                    row[2] = action
                packets.update(actor.hook.raw[:actor.hook.packet.numel()])
                d.send(0, answers)
            process.stdin.close()
            require(process.wait(20) == 0 and process.stdout.read(1) == b'', 'Changed simulator exit')
        except BaseException:
            process.kill()
            raise
    wall, used = perf_counter()-start, process_time()-cpu
    if channel:
        channel.close()
    require(not d.remaining[0] and not d.active and len(final) == d.started == 432 and actor.rows == meta['rows']
            and actor.frames == len(storage.frames) == len(tape)-1, 'Truncated rollout')
    game_hash = ref.digest(b''.join(h.digest() for h in d.hashes))
    require((packets.hexdigest(), game_hash) == ref.REFERENCE[arm], 'Packet or per-game evidence changed')
    for (block, descriptors, rows), frame in zip(storage.frames, tape[:-1], strict=True):
        skip = frame[2]*8 if owned else 0
        require(block.flags.owndata and block.flags.writeable and len(rows) == frame[1]
                and descriptors[0, 2] == 4+skip and len(block)-skip == frame[0]//2-frame[2]*8,
                'Invalid storage extent')
        retention.update(memoryview(block[skip:]).cast('B'))
    proof = (draws.hexdigest(), retention.hexdigest(), ref.digest(json.dumps(final).encode()))
    actor.hook = None
    return dict(arm=arm, owned=owned, rows=actor.rows, proof=proof, wall=wall, cpu=used,
                receive=tick, route=route, after=after)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arms', nargs='+', choices=['a', 'b'])
    args = cli.parse_args()
    ref.limit()
    import torch
    from owned_transport import adapt
    torch.set_num_threads(1)
    require(not torch.cuda.is_available(), 'CPU comparison only')
    reference, candidate = frozen(), frozen(transport=adapt)
    for arm in args.arms:
        data = ref.transport.reference(ref.transport.ROOT, arm)
        proof = None
        for mode in ('0110' if arm == 'a' else '1001'):
            owned = mode == '1'
            result = trial(arm, owned, candidate if owned else reference, data)
            require(proof is None or result['proof'] == proof, 'Different retained data or terminal result')
            proof = result['proof']
            print(json.dumps(result), flush=True)


if __name__ == '__main__':
    main()
