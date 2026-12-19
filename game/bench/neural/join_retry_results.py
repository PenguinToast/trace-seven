"""Read the isolated E525 comparison using E491's original validation rules.

From game/ run python -IB bench/neural/join_retry_results.py ATTEMPT.
Use --activity for device sampling after both jobs have sealed.
"""
import argparse
import json
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import integrated_activity
import join_results
import join_retry_plan as plan
from queue_integrated import require


def report(attempt):
    """Bind receipts to E525 while retaining the E470 stock and E428 tensor checks."""
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Expected an E525 attempt')
    with patch.object(join_results, 'plan', plan):
        return join_results.report(attempt)


def activity(attempt):
    """Use the same phase gates and exclude the disposable preflight."""
    require(attempt.parent.resolve() == plan.TARGET.resolve(), 'Expected an E525 attempt')
    with patch.object(integrated_activity, 'join_results', sys.modules[__name__]):
        return integrated_activity.report(attempt)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--activity', action='store_true')
    args = parser.parse_args()
    print(json.dumps((activity if args.activity else report)(args.attempt), allow_nan=False, indent=2))
