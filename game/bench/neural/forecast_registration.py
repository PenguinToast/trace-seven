"""E907. Use rounds 1552–1591 of the third continuation after E851.

The remaining 200 generated rounds have not been consumed by this pilot.
Keep the two chance streams independent and match both arms on each GPU.
"""
from hashlib import sha256
import json
from pathlib import Path
import subprocess

START, ROUNDS, MID = 1552, 40, 16
SEEDS = {'forecast-a': (1481, 1481), 'forecast-b': (1483, 1483)}
TABLE = '15206466ad86ddc71bce75df26da465473947bc283e810186627441ba761c497'
# span_plan.schedule serializes the expanded pairs with JSON Unicode escapes.
REGISTRATIONS = 'd8590106980d502925dd6535dede93468def339dfbd638022202c9795d45f815'
WORKLOAD_BYTES = 16_589_288
WORKLOADS = {f'{job}-{slot}': pin for slot in (0, 1) for job, pin in (
    ('forecast-a', 'a8d8b6b1e35420527f04ecc096e4e91afe99f221983a26933f2783b175ef080f'),
    ('forecast-b', '6ab74fce6c63539590d1b93943701f5e27b39bd5637b42cd11a1b1e518b9b9ba'))}


def _generate():
    script = Path(__file__).with_name('offline')/'runner_rotation.ts'
    result = subprocess.run(['bun', '--no-env-file', '--no-install', script,
                             '--relay', '3', '--arm', 'a'], capture_output=True, check=True)
    counts = json.loads(result.stderr)
    expected = dict(arm='a', start=START, count=240, prints=613, previousPairs=646_947,
                    newPairs=103_200, distinct=103_202,
                    registrations='4261433d3f50e921cb7a94ede1b736410220bbb1fefb3df21a02c85cd338b9fa')
    if (any(counts[k] != v for k, v in expected.items())
            or sha256(result.stdout).hexdigest() != '8467c40cff8b698e110ebd135bf9acadc46aef9840e2ad18873d50b5cc947042'):
        raise ValueError('Changed continuation history')
    doc = json.loads(result.stdout)
    rows = doc['registrations'][:ROUNDS]
    end = max(i for row in rows for pair in row for i in pair)+1
    data = dict(decks=doc['decks'][:end], registrations=rows)
    return json.dumps(data, separators=(',', ':'), ensure_ascii=False).encode()+b'\n'


def table(*, generate=False):
    cache = Path('.neural/forecast-e907.json')
    if not generate and cache.is_file():
        if cache.resolve() != cache.absolute():
            raise ValueError('Unexpected forecast registrations')
        raw = cache.read_bytes()
    else:
        raw = _generate()
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed forecast schedule')
    return raw


if __name__ == '__main__':
    print(sha256(table(generate=True)).hexdigest())
