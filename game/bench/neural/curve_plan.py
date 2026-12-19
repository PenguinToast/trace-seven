"""E398. Four on-policy learning curves, two independent Scratch learners per GPU."""
import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compact_recent_plan as base
from dual_report import require
from queue_curve import ROUNDS, SEEDS, SIM

TARGET = Path('.neural/cloud-curve-e398')
EXE = '.neural/progress-e395'
BINARY = Path('.neural/linux-e394/trace7-sim')
WORKERS = (*base.WORKERS[:2], 'queue_curve.py', *base.WORKERS[2:])
PLAN = '92404888624cde39664f874809326fb4369b69be6101eb20a0039cf3b2c52824'
LAUNCH = 'd2fc658c25a80b20b709db234d769ca3c6d0a2bbe5118f2a39159f207a3151bf'

# policy_probe.ts --seed NAME --rounds 40 --shards 1 --shard 0
WORKLOADS = {
    'curve-a-0': '9421d6b96f9f6cca8a4d142430fef1222d2c1ca00374899754723c92c6ccc2be',
    'curve-a-1': '143aa420e18c9542804123880a032ebb5a17960bcfd433ef8544b4ec4e4d8efd',
    'curve-b-0': 'fb253c612798e33c49fea44f5248d6ea85dfdfc556c08c263b776f0333cc8d8d',
    'curve-b-1': '392ff8999071f48124bf54461e08ce22b8ab5ef35868bbd8a83cc931cc965d16',
}
REGISTRATIONS = '231f7ed238f84cb266f8731afc5fd1f245af86e49094f93e0c93b94a3e4f971d'


def jobs(source):
    # Preserve the historical references and the baseline evaluation engine.
    result = []
    require(ROUNDS == 40 and SEEDS == {'curve-a': (541, 547), 'curve-b': (557, 563)},
            'Changed curve schedule')
    for spec, name in zip(base.panel.jobs(source), SEEDS, strict=True):
        root = '.neural/'+name
        args = spec['args']
        require(args[4::2] == ['--scratch', '--past', '--exe'] and args[-1] == base.HORIZON.exe,
                'Changed E367 inputs')
        cmd = [args[0], root, '--curve-rounds', str(ROUNDS), *args[4:-1], EXE]
        result.append(dict(name=name, args=cmd, outputs=[root, root+'-controls']))
    return result


def build(check=False):
    study = base.Variant(TARGET, BINARY, EXE, SIM, jobs, WORKERS, PLAN, LAUNCH)
    return base.build(check, variant=study)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    print(json.dumps(build(parser.parse_args().check), indent=2))
