"""E1268. Verify the Ascent training clocks and two verifier assignments.

Run ascent_results.py ATTEMPT [--progress] from the trusted operator.
Keep any restarted course in strength reports, outside clock contrasts.
"""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ascent_plan as plan
import ascent_window
from sustained_operator import readers

worker = plan.worker
api = readers(plan, ascent_window, 'cloud-ascent-e1268',
              {'ascent-a': (1847, 1861), 'ascent-b': (1867, 1871)})
protocol, progress, report = api.protocol, api.progress, api.report
_inputs, _review, _training, _device, _checked = api.inputs, api.review, api.training, api.device, api.checked


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    # A spawned verifier imports the canonical module to check reader identity.
    import ascent_results
    read = ascent_results.progress if args.progress else ascent_results.report
    print(json.dumps(read(args.attempt), allow_nan=False))
