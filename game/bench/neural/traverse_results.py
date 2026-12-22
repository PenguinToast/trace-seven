"""E1343. Verify the Traverse training clocks and two verifier assignments.

Run traverse_results.py ATTEMPT [--progress] from the trusted operator.
Keep any restarted course in strength reports, outside clock contrasts.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import traverse_plan as plan
import traverse_window
from sustained_operator import readers

worker = plan.worker
api = readers(plan, traverse_window, 'cloud-traverse-e1343',
              {'traverse-a': (2003, 2011), 'traverse-b': (2017, 2039)})
protocol, progress, report = api.protocol, api.progress, api.report
_inputs, _review, _training, _device, _checked = api.inputs, api.review, api.training, api.device, api.checked


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    # A spawned verifier imports the canonical module to check reader identity.
    import traverse_results
    read = traverse_results.progress if args.progress else traverse_results.report
    print(json.dumps(read(args.attempt), allow_nan=False))
