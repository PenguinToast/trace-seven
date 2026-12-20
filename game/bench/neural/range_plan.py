"""E712. Train four fresh 103,680-game Scratch streams from E542 A0 and B1.

Run once from game/, then --check --deals to replay all four manifests.
The parent archive supplies the exact independent referee and PPO sources.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import dual_queue
from dual_report import digest, require
from index_replicates import fingerprint
from ordered_curve_plan import PREFIX
from queue_range import EXE, MID, PARENTS, PAST, PAST_SHA, ROUNDS, SCRIPTS, SEEDS, SIM, WORKLOADS, job
from segment_plan import members, read_plan
import range_parents
import range_rate as rate
import span_plan as span
from warm_plan import parent_file

SOURCE = span.TARGET
TARGET = Path('.neural/cloud-range-e712')
BINARY = Path('.neural/linux-e599/trace7-sim')
REFERENCE = span.REFERENCE
EXPECTED_SEEDS = {'range-a': (1061, 1063), 'range-b': (1069, 1087)}
WORKERS = (*span.WORKERS[:2], 'queue_range.py', *span.WORKERS[2:])
REGISTRATIONS = 'b8464a359945598a25917c1d132861d9cc25ae393c148ce41037f259833823e7'
TABLE = 'fa87de883915cbc81d131b6a7668d17cf1d2344e52ab986f6a0d034b5920649c'
PLAN = '824ad1f1d497c089d418382c75fd17f62f7709ff234480c0f3cd11fc77002259'
LAUNCH = '7feb083fc64ad884dafde49baae17e8dcca0075ef6a5fe6039ccafe9fa8dd133'


def jobs():
    return [job([PREFIX+'native_trial.py', '.neural/'+name, '--window-curve', str(ROUNDS),
                 '--scratch', parent_file(name), '--past', PAST, '--exe', EXE]) for name in SEEDS]


def table():
    cache = Path('.neural/range-e712/varied.json')
    if cache.is_file():
        require(cache.resolve() == cache.absolute(), 'Unexpected registration path')
        raw = cache.read_bytes()
    else:
        raw = subprocess.check_output(['bun', HERE/'offline/range_rotation.ts'])
    require(digest(raw) == TABLE, 'Changed registration table')
    return raw


def registration_source(probe):
    """Change only multi-round manifest generation. Keep the entire replay path."""
    original = b'      for (let i = 0; i < rounds; i++) {'
    call = b'JSON.stringify(fullSchedule(values.seed, 1, 0, i))'
    require(probe.count(original) == probe.count(call) == 1, 'Changed schedule entry point')
    load = b"""      const { decks, registrations } = JSON.parse(readFileSync(new URL('./range.json', import.meta.url), 'utf8'))
      if (rounds > registrations.length) throw Error('Incomplete registration schedule')
      function registered(label, i) {
        const pairs = registrations[i].map(pair => pair.map(id => decks[id]))
        return { seed: label + '/' + i + '/0', games: pairs.length, parallel: 128, pairs }
      }
"""
    return probe.replace(original, load+original).replace(call, b'JSON.stringify(registered(values.seed, i))')


def overlay(folder):
    base, lanes, files = read_plan(SOURCE)
    require(fingerprint([base, lanes, files]) == span.PLAN and dual_queue.plan(SOURCE)[1] == span.LAUNCH
            and files[PAST] == PAST_SHA and files[span.EXE] == span.SIM, 'Changed E542 package')
    removed = {span.EXE, PREFIX+'span_parents.py', PREFIX+'warm_rate.py',
               *(parent_file(name) for name in span.SEEDS)}
    members(SOURCE, base, files, overlay=folder, replace=removed)
    expected = {k: v for k, v in files.items() if k not in removed}
    require([k for k in expected if k.endswith('.pt')] == [PAST], 'Unexpected policy inputs')
    probe = '.neural/bounded-ab-source/bench/rust/policy_probe.ts'
    changed = registration_source((folder/probe).read_bytes())
    (folder/probe).write_bytes(changed)
    expected[probe] = digest(changed)
    additions = {EXE: BINARY.read_bytes(), Path(probe).with_name('range.json').as_posix(): table(),
                 PREFIX+'warm_rate.py': (HERE/'range_rate.py').read_bytes().replace(b'\r\n', b'\n'),
                 PREFIX+'range_parents.py': (HERE/'range_parents.py').read_bytes().replace(b'\r\n', b'\n')}
    for name, pin in PARENTS.items():
        raw = range_parents.parent_bytes(name)
        require(digest(raw) == pin and pin != PAST_SHA, 'Wrong continuation parent')
        additions[parent_file(name)] = raw
    require(digest(additions[EXE]) == SIM and not expected.keys() & additions.keys(), 'Wrong E712 inputs')
    for name, raw in additions.items():
        path = folder/name
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as output:
            output.write(raw)
        expected[name] = digest(raw)
    require(all(expected[PREFIX+k] == v for k, v in SCRIPTS.items()), 'Changed E712 learner')
    return base, expected


def build(check=False, deals=False):
    return span.build(check, deals, study=sys.modules[__name__])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    parser.add_argument('--deals', action='store_true')
    args = parser.parse_args()
    print(json.dumps(build(args.check, args.deals)))
