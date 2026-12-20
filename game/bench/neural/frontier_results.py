"""E849. Verify the complete indexed experiment, including any repaired rounds."""
import argparse
from dataclasses import replace
from functools import partial
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import descriptor_gate
from dual_report import digest, require
import frontier_plan as plan
import frontier_registration
import stream_curve_results as stream


def protocol():
    import frontier_parents
    import ordered_learner
    import shared_epoch
    import stream_epoch

    require(plan.TARGET.name == 'cloud-frontier-e849' and plan.ROUNDS == 40
            and tuple(plan.SEEDS) == plan.CROSSOVER.jobs == ('frontier-a', 'frontier-b')
            and plan.SEEDS == plan.adapter.SEEDS and len({s for p in plan.SEEDS.values() for s in p}) == 4
            and plan.PARENTS == {k: frontier_parents.PARENTS[k]['checkpoint'] for k in plan.SEEDS}
            and frontier_parents.PARENTS == plan.adapter.PARENTS
            and plan.WORKLOADS == plan.adapter.WORKLOADS and len(set(plan.WORKLOADS.values())) == 4
            and plan.REGISTRATIONS == frontier_registration.REGISTRATIONS, 'Unexpected frontier assignment')
    for module in (ordered_learner, shared_epoch, frontier_parents, stream_epoch, plan.adapter):
        path = Path(module.__file__)
        require(digest(path.read_bytes().replace(b'\r\n', b'\n')) == plan.SCRIPTS[path.name],
                'Changed frontier verification code')
    return replace(stream.base.HORIZON, root=plan.TARGET.name, key='sample', exe=plan.EXE, rounds=40,
                   seeds=plan.SEEDS, arms={k: {} for k in stream.base.LANES}, manifest=plan.PLAN,
                   launch=plan.LAUNCH, reference=plan.REFERENCE)


rates = partial(stream.rates, treatment='carry', enabled=descriptor_gate.enabled)
progress = partial(stream.progress, plan=plan, protocol=protocol)
report = partial(stream.report, plan=plan, protocol=protocol, measure=rates, comparison='staging')


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    group = cli.add_mutually_exclusive_group()
    group.add_argument('--progress', action='store_true')
    group.add_argument('--growth', action='store_true', help='Pair the two siblings on each development opening')
    args = cli.parse_args()
    value = progress(args.attempt) if args.progress else report(args.attempt, growth=args.growth)
    print(json.dumps(value, allow_nan=False))
