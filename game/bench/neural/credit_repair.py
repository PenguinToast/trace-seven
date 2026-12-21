"""E1007. Replay the retired and accepted E991 access plus five nearby choices.

From operator game/ run credit_repair.py ATTEMPT --exe ACTOR
--sha256 PIN --bun BUN. The executable must be native to the invoking
environment. The two TS oracle paths and the full Rust verifier are
independent of the archived training policies.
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

CASE = ('lane0/0032', 9, '.disputed.json', 144,
        'f2213e05e2c987d9f256a290e8d52fd1545dff3017731ea3fec6ac59e8c1a33b')
TAPES = {
    'retired': 'ab57039df4d7068cf1cc4bd6994079112237ed70cb612cc64b025eec1f3009ae',
    'accepted': '5051bc39bb0f4fa1f2579f971f0534882d35ec242f4a307817e78ca75a53647d',
    'score': '214635a8d8a452e7a3ad290d3d5b3e15d153a5dc6c436204cb69bbf1c66a005a',
    'leave': '5a59247cf70292868631392cd91b244e7d25621db022697b2ae9d56267e28317',
    'trash': '4dce57ded47a239d6008e278d919d2ed803b3fa1a50ba4b52a770e314b513a7b',
    'two': '736c8bb793350de0155cdf9429c6199a4f5fbbe5b00766ac42989394b7b561e1',
    'unmatched': '3891078367613ec3943cd32075e47032f6a735b0acb82f45b2b9dd43cbaea369',
}
ORACLE = prior.ORACLE + r"""
const expand = (moves, n) => [...replay(work, Array(work.games).fill(moves), deal, n)]
const compact = rows => rows.filter(r => r.type === 'step' &&
  !(r.step > 0 && r.actions.length === 1 && r.actions[0].kind === 'continue')).map(r => r.choice)
const start = compact(expand(choices, 132))
assert.deepEqual(start, choices.slice(0, start.length))
for (const fork of [[0,0,0],[0,0,1,0],[0,0,1,1],[1],[2]]) {
  const moves = [...start, ...fork, ...Array(32).fill(0)]
  const rows = expand(moves, 151)
  const m = compact(rows)
  assert.ok(m.length > start.length + fork.length)
  assert.deepEqual(m, moves.slice(0,m.length))
  assert.deepEqual(rows.find(r => r.step === 132).actions.map(a => a.mode), [1, 2, 'unmatched'])
  if (fork[0] === 0) {
    assert.equal(rows.find(r => r.step === 133).actions[0].id, 'nightmare_archive')
    assert.deepEqual(rows.find(r => r.step === 134).actions.map(a => a.mode), ['score','damage'])
    if (fork[2] === 1)
      assert.deepEqual(rows.find(r => r.step === 135).actions.map(a => a.access), ['leave','trash'])
  }
  const verdicts = ['audit','reference'].map(mode => auditor(work, mode)({deal, choices:m, complete:false}))
  assert.deepEqual(verdicts[0],verdicts[1])
  assert.ok(verdicts[0].steps >= 151)
  console.log(JSON.stringify(rows.map(row => JSON.stringify(row)).join('\n') + '\n'))
}
"""


def inputs(attempt):
    jobs, course, scripts = credit_results._inputs(attempt)
    job, = (job for job in jobs if job['name'] == 'credit-b')
    files, manifest, _ = prior.actor.published_window.read(attempt, job)
    credit_results._review(files, manifest, job, course, scripts)
    case = _bind(prior.load, stride=credit_results)(job['name'], files, manifest, CASE)
    evidence = files[CASE[0]+'.disputes.json']
    marker = json.loads(files[CASE[0]+'.ready.json'])
    require(digest(evidence) == marker['files']['.disputes.json']
            and json.loads(evidence)['9']['referee'] == dict(deal=9, mismatch=144)
            and len(case['original']) == 644 and len(case['choices']) == 548
            and case['checked'] == dict(deal=9, winner='runner', steps=909, passes=361,
                                        digest='0d530732501515c86fe7382760da69f078b2f7245b45c58cc60fa5428ffa4757'),
            'Different E991 dispute or resolution')
    return case


def tapes(case, bun):
    command = [bun.resolve(strict=True), '--no-env-file', '--no-install', '--eval', ORACLE]
    raw = subprocess.check_output(command, cwd=prior.ROOT, input=json.dumps(case).encode())
    traces = {k: json.loads(line).encode() for k, line in zip(TAPES, raw.splitlines(), strict=True)}
    require({k: digest(trace) for k, trace in traces.items()} == TAPES,
            'Changed reference replay or access branches')
    return traces


def verify(exe, pin, traces):
    prior.actor.pinned(exe, pin)
    steps = dict(retired=144, accepted=909)
    checks = {name: prior.verify([exe], tape, steps.get(name, 151), name == 'accepted')
              for name, tape in traces.items()}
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
