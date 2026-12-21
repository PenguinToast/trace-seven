"""E1033. Check E991's retired Ob/Stavka approach and all four sacrifice options.

From operator game/ run credit_approach.py ATTEMPT --exe ACTOR --sha256 PIN
--bun BUN. All five tapes are diagnostic prefixes. No replacement is replayed.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_results
import repair_replay as prior
from dual_report import digest, require
from span_window import _bind

CASE = ('lane1/0146', 253, '.disputed.json', 268,
        'af22e4a6ba717d6cb7045f113df1c3b582f22c761748af1095ec408e8e8acb56')
TAPES = {
    'retired': '34950f2dc32ada93060c11def0b1924eceb37c7a2f3f2d967f8996c17a8b897e',
    'afshar': '257a6be05fc8aa1ac6cb51963b217397780e71e57035da7541c5405e3f936135',
    'kessleroid': 'b9dd4a2a6e55b5ed6860340b89226411b1b16409696a91232a1d6a052ec00f57',
    'stavka': '971d4fc119a7ee1a06c485d00203f6c8b909bdaaab4eb241e3830060611437b5',
    'decline': 'de2d998e9f7d6360946d093eb350852c8f0a2f0e878fdc243b661103c89f8751',
}
ORACLE = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { replay } from './bench/rust/policy_probe.ts'
const { work, deal, original, steps } = JSON.parse(readFileSync(0, 'utf8'))
const judges = ['audit', 'reference'].map(mode => auditor(work, mode))
for (const judge of judges)
  assert.throws(() => judge({deal, choices:original, complete:false}), e => e.step === steps)
const expand = (moves, n) => [...replay(work, Array(work.games).fill(moves), deal, n)]
const compact = rows => rows.filter(r => r.type === 'step' &&
  !(work.forced_passes && r.step > 0 && r.actions.length === 1 && r.actions[0].kind === 'continue')).map(r => r.choice)
const emit = rows => console.log(JSON.stringify(rows.map(row => JSON.stringify(row)).join('\n') + '\n'))
const prefix = expand(original, steps)
emit(prefix)
const start = compact(prefix.filter(r => r.step < 259))
assert.deepEqual(start, original.slice(0, start.length))
assert.equal(original[start.length], 2)
const options = prefix.find(r => r.step === 259).actions
assert.deepEqual(options.map(a => a.id ?? a.mode), ['afshar', 'kessleroid', 'stavka', 'decline'])
assert.equal(options[2].card, 'rd.ice.1')
for (const i of options.keys()) {
  const moves = [...start, i, ...Array(20).fill(0)]
  const rows = expand(moves, 278)
  const choices = compact(rows)
  assert.deepEqual(choices, moves.slice(0, choices.length))
  assert.equal(rows.find(r => r.step === 259).choice, i)
  const results = judges.map(judge => judge({deal, choices, complete:false}))
  assert.deepEqual(results[0], results[1])
  assert.ok(results[0].steps >= 278)
  emit(rows)
}
"""


def inputs(attempt):
    jobs, course, scripts = credit_results._inputs(attempt)
    job, = (job for job in jobs if job['name'] == 'credit-a')
    files, manifest, _ = prior.actor.published_window.read(attempt, job)
    credit_results._review(files, manifest, job, course, scripts)
    case = _bind(prior.load, stride=credit_results)(job['name'], files, manifest, CASE)
    evidence = files[CASE[0]+'.disputes.json']
    marker = json.loads(files[CASE[0]+'.ready.json'])
    require(digest(evidence) == marker['files']['.disputes.json']
            and json.loads(evidence)['253']['referee'] == dict(deal=253, mismatch=268)
            and len(case['original']) == 830, 'Different E991 approach dispute')
    return {key: case[key] for key in ('work', 'original', 'deal', 'steps')}


def tapes(case, bun):
    command = [bun.resolve(strict=True), '--no-env-file', '--no-install', '--eval', ORACLE]
    raw = subprocess.check_output(command, cwd=prior.ROOT, input=json.dumps(case).encode())
    traces = {k: json.loads(line).encode() for k, line in zip(TAPES, raw.splitlines(), strict=True)}
    require({k: digest(trace) for k, trace in traces.items()} == TAPES, 'Changed approach traces')
    return traces


def verify(exe, pin, traces):
    prior.actor.pinned(exe, pin)
    checks = {k: prior.verify([exe], traces[k], CASE[3] if k == 'retired' else 278, False) for k in TAPES}
    prior.actor.pinned(exe, pin)
    return dict(actor=pin, marker=CASE[-1], checks=checks)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('attempt', type=Path)
    cli.add_argument('--exe', type=Path, required=True)
    cli.add_argument('--sha256', required=True)
    cli.add_argument('--bun', type=Path, required=True)
    args = cli.parse_args()
    results = verify(args.exe.resolve(strict=True), args.sha256, tapes(inputs(args.attempt), args.bun))
    print(json.dumps(results, sort_keys=True))
