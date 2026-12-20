"""E599. Train matched late Scratch policies with two layouts for the second PPO pass."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import end_tiling as adapter
import phase_weight_plan as paired
from phase_weight_plan import REFERENCE, REGISTRATIONS, source
from queue_tiling import EXE, PARENTS, ROUNDS, SCRIPTS, SEEDS, SIM, TREATMENT, WORKLOADS, job


TARGET = Path('.neural/cloud-tiling-e599')
WORKERS = tuple('queue_tiling.py' if name == 'queue_phase.py' else name for name in paired.WORKERS)
FIELD, ENABLED, LABEL = 'tiling', 'shifted', 'tiling'
PLAN = 'be2293e7d3e8a05f689941b1388a2760aa784a67cdac0370989b39e5edf92e08'
LAUNCH = '57acdb2d82a3fe8f1d7a7fb6c3250d4df0d2b4d6fabcbc36738c9e6723e64c63'


def jobs():
    return paired.jobs(sys.modules[__name__])


# Reuse the E549 worker's checked two-pass loop, learning rate and stream
# synchronization. Restore the original layout before saving or resuming.
CALL = 'metrics = ordered.run(epoch, model, opt, sequences, ppo_args, rng, rl=True, resident=resident, **options)'
INTERVENTION = ('                    '+CALL, """                    from end_tiling import second_pass
                    with second_pass(resident, warm['shifted']) if pass_index == 1 else nullcontext() as tiling:
                        """+CALL)


def overlay(folder):
    return paired.overlay(folder, sys.modules[__name__], intervention=INTERVENTION,
                          binary='.neural/linux-e599/trace7-sim')


def build(check=False):
    return source.build(check, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check)))
