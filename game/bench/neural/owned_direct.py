"""E995. Compare the E900 actor against private reads with descriptor-only routing.

From the Windows operator game/ run -IB PATH/owned_direct.py a b on CPU
0x10000. Use the E849 policy seeds and recorded actions. There is no
neural inference, new TS verification, optimizer update or GPU work.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import random
from struct import iter_unpack, pack
import subprocess
import sys
import tarfile
from time import perf_counter, process_time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from indexed_batch import direct, frozen, reference as ref, require
from owned_replay import verify
from owned_transport import adapt, Transfer


FRONTIER = Path('.neural/cloud-frontier-e849/attempt-4e970935c05f4b189088a62b0de74b54')
FLAGS = ('live_ice', 'subroutines', 'captions', 'run_history', 'corp_text', 'access_links', 'current_links')


def originals(meta):
    """Read the signed training seed, never the synthetic E929 RNG."""
    name = meta['name']
    require(name in ('frontier-a/lane0/0004', 'frontier-b/lane1/0005'), 'Wrong policy tape')
    job, lane, _ = name.split('/')
    parts = {}
    with tarfile.open(FRONTIER/(job+'.tar.gz'), 'r|gz') as archive:
        for member in archive:
            if member.name not in (f'.neural/{name}.ready.json', f'.neural/{name}.audit.json'):
                continue
            require(member.isfile() and 0 < member.size < 1 << 20, 'Invalid update member')
            key = 'marker' if member.name.endswith('.ready.json') else 'evidence'
            raw = archive.extractfile(member).read()
            require(key not in parts and ref.digest(raw) == meta[key], 'Wrong E849 member')
            parts[key] = json.loads(raw)
    require(parts.keys() == {'marker', 'evidence'}, 'Missing E849 marker or TS proof')
    seed = parts['marker']['log'][-1]['warm_rate']['seed']
    require(seed == (1327 if lane == 'lane0' else 1373) and
            parts['marker']['files']['.audit.json'] == meta['evidence'] and
            parts['marker']['files']['.choices.json'] == meta['moves'], 'Changed E849 seed or evidence')
    return seed, parts['evidence']['checked']


def prepare(seats, streams, policy_seed, seed, jobs):
    for seat in seats:
        if seat not in streams:
            i, side = seat
            streams[seat] = random.Random(json.dumps([policy_seed, seed, jobs[i]['index'], side]))


def combined():
    """Restore actor counters omitted in the isolated E929 microbenchmark."""
    import torch
    from compact_packet import HEADER
    from stock_upload import Primary

    class Combined(direct(Primary, torch, HEADER)):
        def consume(self, batch):
            shape = super().consume(batch)
            self.frames += 1
            self.rows += shape[0]
            return shape

    return Combined


def dispatch(body, actor, driver, storage, channel, api, streams, policy, seed, done, seen):
    """Model one hot graph handoff, preserving the ordinary fallback rows."""
    from inference import bucket

    begin = perf_counter()
    if channel is None:
        batch = list(body)
        prepare(((x['i'], x['side']) for x in batch), streams, policy, seed, driver.jobs)
        seats = api._decide(batch, {'net': None}, None, None, streams, True, {}, True, 1.,
                            packed_rollout=True, drain_hashes=driver.drain_hashes)
    else:
        batch = body
    n, board, actions = actor.consume(batch)
    key = bucket(n, board, actions, compact=True)
    fallback = None
    if key is None or key not in seen:
        seen.add(key)
        fallback = batch.legacy() if channel else batch
    ready = perf_counter()
    driver.drain_hashes()
    if channel:
        seats = batch.seats()
        prepare(seats, streams, policy, seed, driver.jobs)
        rows = channel.retain(storage)
    else:
        data = memoryview(batch[0]['row'].obj)[16*done:]
        rows = storage.retain(data, actor.index.buf[:n])
    draws = api._draws(seats, streams)
    return seats, rows, draws, fallback, ready-begin, perf_counter()-ready


def validate(fallback, seats, rows):
    if fallback is not None:
        require([(r['i'], r['side']) for r in fallback] == seats and
                all(r['pilot'] == 'net' and r['row'] == obs.data.cast('B')
                    for r, obs in zip(fallback, rows, strict=True)), 'Changed graph fallback')


def trial(arm, mode, api, cls, samples, policy, checked):
    import numpy as np
    from arena import _record
    from compact_packet import Hook
    from descriptor_carry import Frames

    work, meta, tape, pin = samples
    spec = json.loads(work.read_bytes())
    require(ref.digest(work.read_bytes()) == meta['workload'] and ref.digest(ref.EXE.read_bytes()) == ref.BIN
            and spec['games'] == 432 and spec['parallel'] == 384, 'Changed workload')
    jobs = [dict(index=i, corp='net', runner='net') for i in range(432)]
    replies = [[x for x, in iter_unpack('<I', frame[-1])] for frame in tape]
    actor, storage = cls(ref.LIBRARY), Frames()
    finished, streams, pending, seen = [], {}, {}, set()
    packets, ordered, draws, retained = (sha256() for _ in range(4))
    env = {k: v for k, v in os.environ.items() if not k.startswith('TRACE7_')}
    env['TRACE7_POLICY_THREADS'] = '1'
    read = route = overlap = record = send = checks = 0.
    fallback_rows = 0
    cpu, start = process_time(), perf_counter()
    with subprocess.Popen([ref.EXE, 'shadow-policy', work], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, env=env) as child:
        try:
            driver = actor.driver(api.Driver)(child, jobs, 384, True, shadow=True, defer_hashes=True,
                                               **{k: spec.get(k, False) for k in FLAGS})
            channel = Transfer(driver, actor) if mode == 'combined' else None
            actor.hook = Hook(actor.index, driver, pinned=False)
            for (size, count, done, _, _, _), answers in zip(tape, replies, strict=True):
                t = perf_counter()
                msg = driver.receive(0)
                read += perf_counter()-t
                batch = msg['batch']
                require(len(batch) == count and len(msg['results']) == done, 'Wrong terminal or batch count')
                for result in msg['results']:
                    finished.append(result)
                    for side in ('corp', 'runner'):
                        seat = result['i'], side
                        streams.pop(seat, None)
                        # Keep the original sampled action in the final row.
                        trajectory = pending.pop(seat, None)
                        if trajectory and result['winner']:
                            trajectory[-1][0][3] = 1 if result['winner'] == side else -1
                if not count:
                    break
                seats, rows, draw, fallback, pre, post = dispatch(
                    batch, actor, driver, storage, channel, api, streams, policy, spec['seed'], done, seen)
                route += pre
                overlap += post
                t = perf_counter()
                verify(rows, answers, driver.pending)
                validate(fallback, seats, rows)
                fallback_rows += len(fallback) if fallback is not None else 0
                ordered.update(pack('<3I', *actor.hook.stats[:3]))
                draws.update(draw.tobytes())
                packets.update(actor.hook.raw[:actor.hook.packet.numel()])
                width = actor.hook.stats[2]
                # Exercise the actual trajectory recorder without generating policy weights.
                output = np.zeros((count, width+193), dtype=np.float32)
                checks += perf_counter()-t
                t = perf_counter()
                _record(pending, seats, rows, answers, output, width, False)
                record += perf_counter()-t
                t = perf_counter()
                driver.send(0, answers)
                send += perf_counter()-t
            child.stdin.close()
            require(child.wait(20) == 0 and not child.stdout.read(1), 'Unexpected simulator exit')
        except BaseException:
            if child.poll() is None:
                child.kill()
            raise
    wall, used = perf_counter()-start, process_time()-cpu
    if channel:
        channel.close()
    require(not driver.remaining[0] and not driver.active and not driver.pending and not driver._unhashed
            and not pending and not streams and len(finished) == driver.started == 432
            and actor.rows == meta['rows'] and actor.frames == len(storage.frames) == len(tape)-1,
            'Incomplete replay')
    games = ref.digest(b''.join(h.digest() for h in driver.hashes))
    require((packets.hexdigest(), games) == ref.REFERENCE[arm], 'Changed packets or per-game audit')
    # Normalize away the private terminal prefix, including on refill frames.
    for (block, descriptors, rows), frame in zip(storage.frames, tape[:-1], strict=True):
        skip = frame[2]*8 if channel else 0
        require(block.flags.owndata and block.flags.writeable and len(rows) == frame[1]
                and descriptors[0, 2] == 4+skip and len(block)-skip == frame[0]//2-frame[2]*8,
                'Invalid retained frame')
        ordered.update(descriptors[:, :2].tobytes())
        retained.update(memoryview(block[skip:]).cast('B'))
    proof = dict(packets=packets.hexdigest(), games=games, ordered=ordered.hexdigest(), draws=draws.hexdigest(),
                 retained=retained.hexdigest(), outcomes=ref.digest(json.dumps(finished).encode()),
                 trace=ref.digest(json.dumps(driver.trace).encode()), fallback_rows=fallback_rows)
    require(proof['trace'] == meta['moves'], 'Changed accepted action stream')
    verdict = [dict(deal=r['i'], winner=r['winner'], steps=r['steps'], passes=r['forced_passes'],
                    digest=driver.hashes[r['i']].hexdigest()) for r in finished]
    require(sorted(verdict, key=lambda x: x['deal']) == checked, 'Changed per-deal TS verdict')
    actor.hook = None
    return dict(arm=arm, tape=pin, mode=mode, policy=policy, rows=actor.rows, frames=actor.frames,
                proof=proof, wall=wall, cpu=used, read=read, route=route, overlap=overlap, record=record,
                send=send, checks=checks)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arms', nargs='+', choices=('a', 'b'))
    cli.add_argument('--swap', action='store_true', help='Reverse the treatment order on both tapes')
    args = cli.parse_args()
    require(len(set(args.arms)) == len(args.arms) and os.environ['CUDA_VISIBLE_DEVICES'] == '-1', 'CPU only')
    from circuit_panels import place_scorer
    require(place_scorer(0x10000)['mask'] == 0x10000, 'Spare CPU only')
    import torch
    from stock_upload import Primary

    torch.set_num_threads(1)
    require(not torch.cuda.is_available(), 'Unexpected GPU')
    protocols = {'A': ('ordinary', frozen(), Primary), 'B': ('combined', frozen(transport=adapt), combined())}
    for arm in args.arms:
        samples = ref.transport.reference(ref.transport.ROOT, arm)
        policy, checked = originals(samples[1])
        proof = None
        for token in ('ABBA' if (arm == 'a') != args.swap else 'BAAB'):
            result = trial(arm, *protocols[token], samples, policy, checked)
            require(proof is None or result['proof'] == proof, 'Different rollout evidence')
            proof = result['proof']
            print(json.dumps(result, allow_nan=False), flush=True)


if __name__ == '__main__':
    main()
