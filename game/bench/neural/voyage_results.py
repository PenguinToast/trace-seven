"""E1505. Verify both workers' Advance descendants and independent audits."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import voyage_plan as plan
import voyage_window
from sustained_operator import readers

worker = plan.worker
api = readers(plan, voyage_window, 'cloud-voyage-e1505',
              {'voyage-a': (2089, 2099), 'voyage-b': (2111, 2113)})
protocol, progress, report = api.protocol, api.progress, api.report
_inputs, _review, _training, _device, _checked = api.inputs, api.review, api.training, api.device, api.checked


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--progress', action='store_true')
    args = cli.parse_args()
    import voyage_results
    read = voyage_results.progress if args.progress else voyage_results.report
    print(json.dumps(read(args.attempt), allow_nan=False))
