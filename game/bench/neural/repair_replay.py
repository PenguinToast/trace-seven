"""E971. Check both archived E900 repairs against an explicitly pinned actor.

From the operator game/ run python -IB PATH/repair_replay.py ATTEMPT
--exe ACTOR --sha256 PIN --bun BUN. Uses this checkout's TS oracle and keeps
the expanded tapes in memory. Prefixes are diagnostics, never training inputs.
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
"""


def load(attempt, job, course, scripts):
    name = job['name']
    stem, deal, suffix, steps, marker = CASES[name]
    files, window, archive = actor.published_window.read(attempt, job)
    stride._review(files, window, job, course, scripts)
    require(window['markers'][stem] == marker, 'Wrong repair marker')
    lane, number = stem.split('/')
    schedule = json.loads(files[lane+'-workload.json'])['rounds'][int(number)]
    data, choices, checked, _ = actor.inputs(name, stem, marker, files, schedule, gates=stride.worker.CROSSOVER)
    raw = files[stem+suffix]
    require(digest(raw) == json.loads(files[stem+'.ready.json'])['files'][suffix], 'Changed repair tape')
    return archive, dict(work=json.loads(data), deal=deal, original=json.loads(raw)[deal], choices=choices[deal],
                         checked=checked[deal], steps=steps, disputed=suffix == '.disputed.json')


def verify(command, tape, steps, complete):
    proc = subprocess.run([*command, 'verify', '-'], input=tape, stdout=subprocess.PIPE)
    out = json.loads(proc.stdout)
    require(proc.returncode == int(not complete) and out['passed'] is complete
            and out['complete'] == int(complete) and out['truncated'] == int(not complete)
            and not out['first'] and out['unsupported'] == 0 and out['checkedSamples'] > 0
            and out['checkedMenus'] == out['checkedTensors'] == out['checkedStates']-1 == steps,
            f"Mismatch on {steps}-step trace: {str(out['first'])[:180]}")
    return dict(sha256=digest(tape), steps=steps, samples=out['checkedSamples'], complete=complete)


def main(args):
    exe = args.exe.resolve(strict=True)
    actor.pinned(exe, args.sha256)
    command = [exe]
    if os.name == 'nt' and exe.suffix != '.exe':
        command = ['wsl.exe', '--distribution', 'Ubuntu-24.04', '--exec', '/usr/bin/nice', '-n', '19',
                   '/usr/bin/taskset', '-c', args.cpus, '/usr/bin/env', 'CUDA_VISIBLE_DEVICES=-1',
                   '/mnt/'+exe.drive[0].lower()+exe.as_posix()[2:]]
    jobs, course, scripts = stride._inputs(args.attempt)
    reports = {}
    for job in jobs:
        archive, case = load(args.attempt, job, course, scripts)
        raw = subprocess.check_output([args.bun.resolve(strict=True), '--no-env-file', '--no-install',
                                       '--eval', ORACLE], cwd=ROOT, input=json.dumps(case).encode())
        prefix, game = (json.loads(line).encode() for line in raw.splitlines())
        reports[job['name']] = dict(archive=archive, deal=case['deal'],
                                    prefix=verify(command, prefix, case['steps'], False),
                                    accepted=verify(command, game, case['checked']['steps'], True))
    require(reports.keys() == CASES.keys(), 'Missing repair')
    actor.pinned(exe, args.sha256)
    print(json.dumps(dict(actor=args.sha256, repairs=reports)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--bun', type=Path, required=True)
    parser.add_argument('--cpus', default='4-15', help='WSL taskset CPU list')
    main(parser.parse_args())
