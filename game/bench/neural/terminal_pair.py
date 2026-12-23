"""E972. Check the two terminal archives on separate operator cores.

Opt in only on the trusted machine with headroom for both expanded trials.
Each side runs the same frozen validator. The second process reconstructs
the signed course from disk. No serialization or reuse of on-disk reports.
"""
from concurrent.futures import ProcessPoolExecutor
from importlib import import_module
from multiprocessing import get_context
import os
from pathlib import Path
from time import perf_counter

from heads_replicates import receipts, require


READERS = {'cloud-relay-e859': 'relay_results', 'cloud-stride-e900': 'stride_results',
           'cloud-credit-e991': 'credit_results', 'cloud-cache-e1027': 'cache_results',
           'cloud-sweep-e1100': 'sweep_results', 'cloud-sustain-e1148': 'sustain_results',
           'cloud-grow-e1201': 'grow_results', 'cloud-reach-e1239': 'reach_results',
          'cloud-ascent-e1268': 'ascent_results',
          'cloud-summit-e1293': 'summit_results', 'cloud-traverse-e1343': 'traverse_results',
          'cloud-advance-e1442': 'advance_results', 'cloud-voyage-e1505': 'voyage_results',
          'cloud-line-e1534': 'line_results'}


def _reader(attempt):
    reader = import_module(READERS[attempt.parent.name])
    expected = Path(__file__).resolve().with_name(reader.__name__+'.py')
    require(Path(reader.__file__).resolve(strict=True) == expected, 'Unexpected terminal reader')
    return reader


def _second(attempt, inputs):
    from circuit_results import VerifiedTerminals
    reader = _reader(attempt)
    jobs, course, scripts = reader._inputs(attempt)
    study = reader.protocol()
    hashes = receipts(attempt/'campaign.log', attempt, study=study)
    key = VerifiedTerminals.key(attempt, study, jobs, course.parents, scripts, hashes, reader._device)
    require(key[-1] == inputs and len(jobs) == 2, 'Terminal assignment changed in child')
    job = jobs[1]
    return reader._device(attempt, job, hashes[job['name']], 1, course, scripts)


def check_pair(rows, jobs, hashes):
    require(len(rows) == len(jobs) == len(hashes) == 2 and jobs[0]['name'] != jobs[1]['name']
            and all(type(row['slot']) is int and row['slot'] == i and row['job'] == jobs[i]['name']
                    and row['archive'] == hashes[row['job']] and row['games'] == 480*432
                    for i, row in enumerate(rows)), 'Inconsistent terminal pair')
    return rows


def verify(attempt, key, jobs, hashes, course, scripts):
    reader = _reader(attempt)
    require(len(jobs) == 2 and key[:3] == (os.getpid(), reader._device, attempt.absolute()),
            'Expected the original operator and reader')
    with ProcessPoolExecutor(max_workers=1, mp_context=get_context('spawn')) as pool:
        other = pool.submit(_second, attempt.absolute(), key[-1])
        first = reader._device(attempt, jobs[0], hashes[jobs[0]['name']], 0, course, scripts)
        return check_pair([first, other.result()], jobs, hashes)


def benchmark(attempt):
    """Compare cold and cached reports to a previously verified terminal pair."""
    import json
    from hashlib import sha256
    from unittest.mock import patch
    from circuit_results import _verified
    reader = _reader(attempt)
    verified = attempt/(reader.__name__.split('_')[0]+'.verified.json')
    reference = json.loads(verified.read_bytes())
    for mode in ('1', '0'):
        _verified.last = None
        with patch.dict(os.environ, TRACE7_VERIFY_PAIR=mode):
            for cache in ('cold', 'warm'):
                start = perf_counter()
                raw = json.dumps(reader.report(attempt), allow_nan=False, sort_keys=True).encode()
                require(json.loads(raw) == reference, 'Changed benchmark report')
                print(mode, cache, round(perf_counter()-start, 3), sha256(raw).hexdigest(), flush=True)


if __name__ == '__main__':
    import sys
    benchmark(Path(sys.argv[1]).resolve(strict=True))
