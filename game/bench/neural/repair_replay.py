"""E971/E979. Check the archived E900 repairs against an explicitly pinned actor.

From the operator game/ run python -IB PATH/repair_replay.py ATTEMPT
--exe ACTOR --sha256 PIN --bun BUN. Uses this checkout's TS oracle and keeps
the expanded tapes in memory. Add --terminal for the last recovery and its
five continuations. Prefixes are diagnostics, never training inputs.

E1129: add --export-fixtures NEW_DIR to authenticate both terminal archives,
run all three cases and save just their registered pairs and decisions.
Replace ATTEMPT with --fixtures DIR to repeat that check without archives.
Neither mode can certify an update or reconstruct the original workload.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as actor
from dual_report import digest, require
import stride_results as stride

# The ready markers bind the rejected decisions as well as their replacements.
CASES = {
    'stride-a': ('lane0/0174', 382, '.disputed.json', 777,
                 'cfc18c7c074e843ac873b909705e2b50b2e5055cb1aa4a2cc082fc346802c4bb'),
    'stride-b': ('lane1/0135', 121, '.provisional.json', 440,
                 'd3a2ea4d49d3f13892bf9c91f54ac14f44b0b050ba483b207aff5031d3ff450d'),
}

MEMORY = ('lane1/0222', 386, '.provisional.json', 994,
          'fb7e2de6c881955cdae984fc37c2b3823451379dfc04e9310c5d1668869c40bb')
# Independently replayed with the private E901 TS verifier, in rig order.
BRANCHES = (
    '3b7d47b3f8d1eb92b82b583a27ced95d776f7d21c3f3d6acedb60b3f7aed4341',
    '59700b9627665aa78eab87522f47ec54fb28bb28f891ab1d36d1219b3358067d',
    '9e9c3585bf16c001032340803d4f1d8c8bdeea2443effe85aa6da4964106e064',
    'cc4839cedd08dc641e7cf1fa4cdc9061975193136ec0acc94a644dddd1850c03',
    '82ed04b63a010ddf587411f53eb03c2614c778b7682965b5d6e7442923d758d7',
)

ORACLE = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { replay } from './bench/rust/policy_probe.ts'
const {work, deal, original, choices, checked, steps, disputed} = JSON.parse(readFileSync(0, 'utf8'))
const prefix = []
for (const mode of ['audit', 'reference']) {
  const judge = auditor(work, mode)
  assert.deepEqual(judge({deal, choices, complete:true}), checked)
  const attempt = () => judge({deal, choices:original, complete:false})
  if (disputed) assert.throws(attempt, e => e.step === steps)
  else prefix.push(attempt())
}
if (!disputed) {
  assert.deepEqual(prefix[0], prefix[1])
  assert.equal(prefix[0].steps, steps)
  assert.equal(prefix[0].winner, null)
}
for (const [moves, limit] of [[original, steps], [choices, undefined]]) {
  const rows = replay(work, Array(work.games).fill(moves), deal, limit)
  console.log(JSON.stringify(Array.from(rows, row => JSON.stringify(row)).join('\n') + '\n'))
}
if (work.seed === 'stride-a-1/222/0' && deal === 386) {
  for (let i = 0; i < 5; i++) {
    const moves = [...original, i, ...Array(20).fill(0)]
    const rows = [...replay(work, Array(work.games).fill(moves), deal, 1004)]
    const pick = rows.find(r => r.step === 994)
    assert.equal(pick.actions.length, 5)
    assert.equal(pick.actions[pick.choice].card, 'rig.' + i)
    console.log(JSON.stringify(rows.map(row => JSON.stringify(row)).join('\n') + '\n'))
  }
}
"""


def load(name, files, window, spec):
    stem, deal, suffix, steps, marker = spec
    require(window['markers'][stem] == marker, 'Wrong repair marker')
    lane, number = stem.split('/')
    schedule = json.loads(files[lane+'-workload.json'])['rounds'][int(number)]
    data, choices, checked, _ = actor.inputs(name, stem, marker, files, schedule, gates=stride.worker.CROSSOVER)
    raw = files[stem+suffix]
    require(digest(raw) == json.loads(files[stem+'.ready.json'])['files'][suffix], 'Changed repair tape')
    return dict(work=json.loads(data), deal=deal, original=json.loads(raw)[deal], choices=choices[deal],
                checked=checked[deal], steps=steps, disputed=suffix == '.disputed.json')


def verify(command, tape, steps, complete):
    proc = subprocess.run([*command, 'verify', '-'], input=tape, stdout=subprocess.PIPE)
    out = json.loads(proc.stdout)
    # Truncation already makes the binary exit 1. Tensor failures are
    # recorded separately from rule mismatches and do not stop the replay.
    require(proc.returncode == int(not complete) and out['passed'] is complete
            and out['complete'] == int(complete) and out['truncated'] == int(not complete)
            and not out['first'] and out['unsupported'] == 0 and out['checkedSamples'] > 0
            and out.get('differentTensors') == 0 and out.get('firstTensor') == {}
            and out.get('tensorDifferences') == {} and out.get('tensorFailures') == []
            and out['checkedMenus'] == out['checkedTensors'] == out['checkedStates']-1 == steps,
            f"Mismatch on {steps}-step trace, first={str(out['first'])[:180]}, "
            f"differentTensors={out.get('differentTensors')}, firstTensor={str(out.get('firstTensor'))[:240]}")
    return dict(sha256=digest(tape), steps=steps, samples=out['checkedSamples'], complete=complete)


# The input pin binds both archive hashes, the original marker IDs and the
# exact repaired and rejected choices. The output pin is the canonical
# repairs object from E979, excluding the actor binary being tested.
FIXTURES = '6853141e8589f9c5c579b97347d1c356ff7d71873bd5dcf5daf4a184f89550e4'
REPAIR_PROOF = '3dbedfdc158f05d42b55dbd989bfe50708681420cc4fabc8b669bbcdb3ee98e8'


def archived_cases(attempt, terminal):
    jobs, course, scripts = stride._inputs(attempt)
    cases = {}
    for job in jobs:
        name = job['name']
        files, window, archive = actor.published_window.read(attempt, job)
        stride._review(files, window, job, course, scripts)
        cases[name] = archive, load(name, files, window, CASES[name])
        if terminal and name == 'stride-a':
            cases['memory'] = archive, load(name, files, window, MEMORY)
        del files
    return cases


def encode_fixtures(cases):
    rows = {}
    for key, (archive, case) in cases.items():
        spec = MEMORY if key == 'memory' else CASES[key]
        work = case['work'].copy()
        pair = work.pop('pairs')[case['deal']]
        rows[key] = dict(archive=archive, stem=spec[0], marker=spec[-1], pair=pair, case=dict(case, work=work))
    # Registration key order is significant to the game. Never sort it.
    return (json.dumps(rows, separators=(',', ':'), allow_nan=False)+'\n').encode()


def decode_fixtures(data):
    require(digest(data) == FIXTURES, 'Changed E900 repair fixtures')
    cases = {}
    for key, row in json.loads(data).items():
        spec = MEMORY if key == 'memory' else CASES[key]
        case = row['case']
        require((row['stem'], case['deal'], case['steps'], row['marker']) ==
                (spec[0], spec[1], spec[3], spec[-1]), 'Changed E900 repair identity')
        # The oracle uses only this deal. Preserve its RNG index while
        # satisfying replay's one-pair-per-game workload shape.
        work = case['work']
        work['pairs'] = [row['pair']] * work['games']
        cases[key] = row['archive'], case
    return cases


def read_fixtures(folder):
    path = folder/'repairs.json'
    require(path.is_file() and not path.is_symlink() and path.stat().st_size < 16384,
            'Expected a small E900 repair fixture')
    return decode_fixtures(path.read_bytes())


def main(args):
    exe = args.exe.resolve(strict=True)
    actor.pinned(exe, args.sha256)
    command = [exe]
    if os.name == 'nt' and exe.suffix != '.exe':
        command = ['wsl.exe', '--distribution', 'Ubuntu-24.04', '--exec', '/usr/bin/nice', '-n', '19',
                   '/usr/bin/taskset', '-c', args.cpus, '/usr/bin/env', 'CUDA_VISIBLE_DEVICES=-1',
                   '/mnt/'+exe.drive[0].lower()+exe.as_posix()[2:]]
    terminal = args.terminal or bool(args.fixtures or args.export_fixtures)
    if args.fixtures:
        cases = read_fixtures(args.fixtures)
    else:
        cases = archived_cases(args.attempt, terminal)
        if args.export_fixtures:
            data = encode_fixtures(cases)
            cases = decode_fixtures(data)
    reports = {}
    for key, (archive, case) in cases.items():
        raw = subprocess.check_output([args.bun.resolve(strict=True), '--no-env-file', '--no-install',
                                       '--eval', ORACLE], cwd=ROOT, input=json.dumps(case).encode())
        prefix, game, *branches = (json.loads(line).encode() for line in raw.splitlines())
        expected = BRANCHES if key == 'memory' else ()
        require(tuple(map(digest, branches)) == expected, 'Changed TS memory choices or continuations')
        record = reports[key] = dict(archive=archive, deal=case['deal'],
                                     prefix=verify(command, prefix, case['steps'], False),
                                     accepted=verify(command, game, case['checked']['steps'], True))
        if branches:
            record['paths'] = [verify(command, tape, 1004, False) for tape in branches]
    require(reports.keys() == (CASES.keys() | ({'memory'} if terminal else set())), 'Missing repair')
    if args.fixtures or args.export_fixtures:
        proof = json.dumps(reports, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()
        require(digest(proof) == REPAIR_PROOF, 'Different E979 traces or verifier counts')
    actor.pinned(exe, args.sha256)
    if args.export_fixtures:
        folder = args.export_fixtures
        folder.mkdir(mode=0o700)
        with (folder/'repairs.json').open('xb') as out:
            out.write(data)
        require(read_fixtures(folder) == cases, 'Repair fixture readback failed')
    print(json.dumps(dict(actor=args.sha256, repairs=reports)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument('attempt', type=Path, nargs='?')
    source.add_argument('--fixtures', type=Path, metavar='DIR')
    parser.add_argument('--export-fixtures', type=Path, metavar='NEW_DIR')
    parser.add_argument('--terminal', action='store_true')
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--bun', type=Path, required=True)
    parser.add_argument('--cpus', default='4-15', help='WSL taskset CPU list')
    args = parser.parse_args()
    if args.fixtures and args.export_fixtures:
        parser.error('--export-fixtures requires the original attempt')
    main(args)
