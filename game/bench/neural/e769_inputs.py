"""E769. Start a new full-pool control from independently verified E712 endpoints.

From game/ use --parents ATTEMPT once, then --stage for fresh schedules.
The ordinary learner checks the hashes again on each child's path.
"""
import argparse
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dual_report import digest, require


REPORT = '72bcd6f4fb59cce4c50f3053f63f69b8d37238782854c6c67c51a89d6215c072'
ROOT = Path('.neural/scatter-e769')
PARENTS = {arm: Path('.neural/parents-e769')/(arm+'.pt') for arm in 'ab'}
HASHES = dict(a='a609ac88d767cf95ff25d4c21cdcba2d8f3453ea2658567b8dad9334c642231b',
              b='58d86da19abb777b0dadcb580ad2d530ed5dbdd8ebb6ebf9cc43f74a86fcc774')
AGES = dict(a=223574, b=221640)
PINS = dict(a='3f2a1954657e7adcc33b1631a358b4c13df8565bec580d3f5dd4e47d9b10b575', b='0665c6fefb33b565aafa583a6c4b66e8d7ff9e57397b106fc5a3374e32c61941')
EXE = Path('.neural/engine-e769/trace7-sim.exe')
SIM = '3b109a0b476112e5e73bb9a7be0b22d40ee153f16ab65ff8f85fee77d051f383'


def plan():
    from continued_training import Schedule
    return Schedule(24, dict(a=1201, b=1213), PINS, PARENTS, HASHES, AGES, EXE, SIM)


def parent(path, initial):
    for arm, name in PARENTS.items():
        if initial == HASHES[arm] and path.resolve() == name.absolute():
            return dict(adam_steps=AGES[arm], update=240)


def stage_parents(attempt):
    import range_plan
    from heads_replicates import receipts
    import range_results
    require(attempt.parent == range_plan.TARGET.resolve(strict=True), 'Expected E712')
    raw = (attempt/'range.verified.json').read_bytes()
    require(digest(raw) == REPORT, 'Changed E712 report')
    signed = receipts(attempt/'campaign.log', attempt, study=range_results.protocol())
    weights = {}
    for slot, device in enumerate(json.loads(raw)['devices']):
        name = device['job']
        arm = 'ab'[slot]
        lane = f'lane{slot}'
        require(name == 'range-'+arm and device['endpoints'][lane] == HASHES[arm]
                and device['detail']['training'][lane]['adam_steps']['240'] == AGES[arm],
                'Different parent assignment')
        raw = (attempt/(name+'.tar.gz')).read_bytes()
        require(digest(raw) == signed[name] == device['archive'], 'Wrong archive')
        with tarfile.open(fileobj=BytesIO(raw), mode='r:gz') as archive:
            member = archive.getmember(f'.neural/{name}/{lane}/0239.pt')
            require(member.isfile() and 0 < member.size <= 64 << 20, 'Invalid weight file')
            weights[arm] = archive.extractfile(member).read()
            require(digest(weights[arm]) == HASHES[arm], 'Changed E712 endpoint')
    require(weights.keys() == PARENTS.keys(), 'Missing endpoint')
    PARENTS['a'].parent.mkdir()
    for arm, path in PARENTS.items():
        with path.open('xb') as out:
            out.write(weights[arm])


def stage():
    rounds = {}
    for arm in 'ab':
        raw = subprocess.check_output(['bun', 'bench/neural/offline/runner_rotation.ts', '--scatter', '--arm', arm])
        require(digest(raw) == PINS[arm], 'Changed E769 deals')
        rounds[arm] = raw
    ROOT.mkdir()
    for arm, raw in rounds.items():
        with (ROOT/(arm+'.json')).open('xb') as out:
            out.write(raw)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    task = parser.add_mutually_exclusive_group(required=True)
    task.add_argument('--parents', type=Path)
    task.add_argument('--stage', action='store_true')
    args = parser.parse_args()
    if args.parents:
        stage_parents(args.parents.resolve(strict=True))
    else:
        stage()
