"""E1017. Replay E900 round 213 on exact E979 and two serial-tail variants.

Run actor_tail_build.py on the operator first. From game/ under Ubuntu 24.04:
CUDA_VISIBLE_DEVICES=-1 nice -n 15 taskset -c 12-18 python3 -IB SCRIPT E900_ATTEMPT --pins SHA24 SHA48
Each tape uses two mirrored comparisons. The delay is a minimum response
gap after an entire frame arrives. The simulator alone has six threads.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import resource
import signal
import statistics
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_tail_build as build
from actor_tail_build import check, regular, CUTS, DEST, POLICY
import mapped_transport as replay


# E993 ordinary stock proofs over every response and length-prefixed body.
GOLD = (
    '66294e203cfde10e721b88e47d9cd05c8a4825fa34b1cb9343b27f1b93fe17ab',
    '1c5e9ca7aa882630830647ae77cd9084feaaa584e9cd84e8e912ee86d4c53aa7',
    'd790518880c0c44ae751d36969139c7f45592ffd0aba527e102678aad51ccd46',
    '20fb4a02a33dbad8e138dc1c6af221defe90ca53575f5b52ebc9cf1cdfc3013a',
)


def actors(pins):
    stock = build.verify_stock()
    policy = regular(Path(__file__).resolve().parents[2]/POLICY).replace(b'\r\n', b'\n')
    check(sha256(policy).hexdigest() == stock['files'][POLICY], 'Changed E979 policy implementation')
    result = {6: (build.STOCK, build.ORIGINAL)}
    for cut, pin in zip(CUTS[1:], pins, strict=True):
        path = DEST/f'sim-{cut}'
        binary = regular(path)
        stamp = json.loads(regular(DEST/f'build-{cut}.json'))
        changed = build.variant({POLICY: policy}, cut)[POLICY]
        files = stock['files'] | {POLICY: sha256(changed).hexdigest()}
        source = sha256(json.dumps(files, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
        check(stamp == dict(files=files, source=source, threshold=cut, base=build.SOURCE, commit=build.COMMIT,
                            target=stock['target'], strip=stock['strip'], rustc=stock['rustc'],
                            bytes=len(binary), sha256=pin) and sha256(binary).hexdigest() == pin,
              'Changed actor or unexpected source delta')
        result[cut] = path, pin
    check(len({p for _, p in result.values()}) == 3, 'Repeated threshold build')
    return result


def measure(path, batch, cut, actor, delay, verify):
    # Attribute header wait to the previous reply. That is the frame whose
    # tick chose serial versus pool. Count dispatches, not observed wakes.
    stats = dict(batches=[0]*4, waits=[0.]*4, dispatches=0)
    wire = sha256()

    class Profile(replay.Transport):
        last = None

        def read(self, n):
            header, prior = not self.next_body, self.head_s
            raw = super().read(n)
            wire.update(raw)
            if header:
                if self.last:
                    group = sum(self.last > t for t in CUTS)
                    stats['batches'][group] += 1
                    stats['waits'][group] += self.head_s-prior
                    stats['dispatches'] += 5*int(self.last > cut)
                self.last = self.reply//4
            return raw

    with patch.object(replay, 'Transport', Profile):
        old = resource.getrusage(resource.RUSAGE_CHILDREN)
        result = replay.trial(path, batch, 'ordinary', 6, delay, None, verify, binary=actor[0], pin=actor[1])
        actual = resource.getrusage(resource.RUSAGE_CHILDREN)
    check(sum(stats['batches'])+1 == result['frames'], 'Missing tick')
    return dict(result, **stats, cut=cut, wire=wire.hexdigest(), tail=sum(stats['waits'][1:3]),
                voluntary=actual.ru_nvcsw-old.ru_nvcsw, involuntary=actual.ru_nivcsw-old.ru_nivcsw)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--pins', nargs=2, required=True)
    cli.add_argument('--delay-ms', type=int, choices=(0, 2, 5), default=2)
    args = cli.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    check(os.environ.get('CUDA_VISIBLE_DEVICES') == '-1' and 6 <= len(cpus) <= 7
          and os.getpriority(os.PRIO_PROCESS, 0) >= 15, 'Use background CPUs and hide CUDA')
    builds = actors(args.pins)
    signal.signal(signal.SIGALRM, replay.timeout)
    verify = replay.checker()
    batches = replay.batches(args.attempt.absolute(), 213)
    print(json.dumps(dict(tapes=[x[0] for x in batches], threads=6, pins=args.pins, cpus=cpus)), flush=True)
    records = []
    with TemporaryDirectory() as temp:
        path = Path(temp)/'workload.json'
        for i, batch in enumerate(batches):
            path.write_bytes(batch[1])
            proof = None
            order = CUTS[i%3:]+CUTS[:i%3]
            for cut in order+order[::-1]:
                row = measure(path, batch, cut, builds[cut], args.delay_ms, verify)
                current = row['wire'], row['batches'], row['size']
                check(row['proof'] == GOLD[i] and (proof is None or current == proof), 'Different dispatch or bytes')
                proof = current
                records.append(dict(tape=i, **row))
                print(json.dumps(records[-1]), flush=True)
    check(actors(args.pins) == builds and len(records) == 24, 'Incomplete timing')
    for cut in CUTS:
        cols = 'wall rust cpu head receive retain sleep tail voluntary involuntary dispatches'.split()
        data = [r for r in records if r['cut'] == cut]
        print(json.dumps(dict(cut=cut, means={k: statistics.mean(r[k] for r in data) for k in cols})))


if __name__ == '__main__':
    main()
