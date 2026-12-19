"""Verify an E491 preflight rejection without accepting any timing result."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import join_plan as plan
from queue_integrated import require
import stream_queue as stream


def report(attempt):
    attempt = attempt.absolute()
    require(attempt.resolve(strict=True) == attempt and attempt.parent == plan.TARGET.resolve()
            and plan.LAUNCH == stream.JOIN_LAUNCH, 'Unexpected rejection source')
    pins = plan.build(check=True)
    lines = (attempt/'campaign.log').read_text().splitlines()
    require(lines[:2] == ['dual plan '+plan.TARGET.name+' '+plan.LAUNCH, 'attempt '+str(attempt)]
            and not any(set(line.split()) & {'completed', 'frozen', 'backed'} for line in lines)
            and not any(attempt.glob('*.tar.gz')) and not any(attempt.glob('*.freezing')),
            'Expected no measurements or saved outputs')
    jobs, _ = plan.jobs()
    errors = {}
    for slot, job in enumerate(jobs):
        name = job['name']
        path = attempt/(name+'.failed.log')
        require(not job['outputs'] and path.resolve(strict=True) == path and 0 < path.stat().st_size <= 65536,
                'Expected a standalone failure record')
        raw = path.read_bytes()
        stream.check_join_failure(slot, raw)
        digest = sha256(raw).hexdigest()
        require([line.split()[1:3] for line in lines if line.startswith('device ') and name in line.split()]
                == [[str(slot), name]] and any(line.startswith('starting '+name+' restored markers 0 ') for line in lines)
                and {line.split()[2] for line in lines if line.startswith('rejected '+name+' ')} == {digest},
                'Unmatched launch or rejection receipt')
        errors[name] = digest
    require(len(errors) == 2 and len(set(errors.values())) == 2, 'Incomplete device pair')
    return dict(pins=pins, accepted=False, exact=False, comparisons=None, failures=errors,
                reason='CUDA module load failed with invalid device context in the initial gradient check. '
                       'No timed updates on either device.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    print(json.dumps(report(parser.parse_args().attempt), indent=2, allow_nan=False))
