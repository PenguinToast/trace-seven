"""E993. Prepare one settled calibration round for offline compiler profiling.

Capture the original reply bytes and an exact digest over all stdout after
validating every decision against TS. Exclude this round from timings.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import signal
import sys
from tempfile import TemporaryDirectory
import subprocess
import os

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gnu_actor import check, source, STOCK
import mapped_transport as base


class Transcript:
    def __init__(self, child):
        self.raw = bytearray()
        self.child = child
        self.digest = sha256()

    def read(self, n):
        data = self.child.stdout.read(n)
        self.digest.update(data)
        return data

    def write(self, data):
        self.raw.extend(data)
        return self.child.stdin.write(data)

    def flush(self):
        self.child.stdin.flush()


def calibrate(attempt):
    source()
    signal.signal(signal.SIGALRM, base.timeout)
    rows = []
    with TemporaryDirectory() as tmp:
        for info, work, choices, outcomes in base.batches(attempt.absolute(), 117):
            path = Path(tmp)/'calibration.json'
            path.write_bytes(work)
            with subprocess.Popen([STOCK, 'shadow-policy', path], env={'TRACE7_POLICY_THREADS': '1'},
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
                try:
                    signal.alarm(100)
                    capture = Transcript(child)
                    counts = base.replay.check_frames(capture, capture, choices, outcomes, 384)
                    child.stdin.close()
                    check(child.wait(timeout=10) == 0 and not child.stdout.read(1), 'Actor failure')
                except BaseException:
                    child.kill()
                    raise
                finally:
                    signal.alarm(0)
            check(counts == {k: info[k] for k in counts} and len(capture.raw) == 4*counts['rows'],
                  'Changed calibration trajectory')
            rows.append(dict(info=info, work=work.decode(), replies=capture.raw.hex(), wire=capture.digest.hexdigest()))
            print(info['job'], info['key'], counts, flush=True)
    raw = json.dumps(rows, sort_keys=True, separators=(',', ':')).encode()
    path = Path('.neural/pgo-calibration-e993.json')
    check(not os.path.lexists(path), 'Calibration already exists')
    with path.open('xb') as out:
        out.write(raw)
    print(sha256(raw).hexdigest(), len(raw))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    calibrate(parser.parse_args().attempt)
