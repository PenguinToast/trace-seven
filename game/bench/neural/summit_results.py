"""E1293. Verify the Summit training clocks and two verifier assignments.

Run summit_results.py ATTEMPT [--progress] from the trusted operator.
Keep any restarted course in strength reports, outside clock contrasts.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import summit_plan as plan
import summit_window
from sustained_operator import readers

worker = plan.worker
api = readers(plan, summit_window, 'cloud-summit-e1293',
              {'summit-a': (1907, 1913), 'summit-b': (1931, 1933)})
protocol, progress, report = api.protocol, api.progress, api.report
_inputs, _review, _training, _device, _checked = api.inputs, api.review, api.training, api.device, api.checked


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    # A spawned verifier imports the canonical module to check reader identity.
    import summit_results
    read = summit_results.progress if args.progress else summit_results.report
    print(json.dumps(read(args.attempt), allow_nan=False))
