"""E388. Reproduce the E349 timing orders with an on-device catalogue backward."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bag_trial
import board_plan


def inject(data):
    import catalogue_bags
    return catalogue_bags.inject(data)


BAGS = board_plan.Variant(
    name='bags', arm='bags', target=Path('.neural/cloud-bags-e388'),
    plan='a18b46970a318bc3c1c455b425fa6ba421c5d5d2ebae5955c0c9cacfb1d8f762',
    launch='2c2feeeefe382a555c9ae01dff016f9a4f56918083e4b0d3670682185537e5b5',
    sources=('bag_trial.py', 'catalogue_bags.py', 'test_catalogue_bags.py'),
    model='52f7e5fc90e07f861edc50a3db16ae4a658558d3fe827f180f9ecae14912f5cb',
    proof=bag_trial.PROOF, inject=inject)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--check', action='store_true')
    mode.add_argument('--results', type=Path)
    args = parser.parse_args()
    data = board_plan.report(args.results, BAGS) if args.results else board_plan.build(args.check, BAGS)
    print(json.dumps(data, indent=2, allow_nan=False))
