"""E1048 and E1054. Replay the E1027 interrupted encounters and alternatives.

From the operator game directory, use cache_encounter.py ATTEMPT --exe ACTOR
--sha256 PIN --bun BUN with a native host executable. Read published evidence
only. Prefixes share a long opening and never count as extra training games.
Use --suppression to select the E1054 recovery with unchanged choices.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import actor_promotion as actor
import cache_results as cache
from dual_report import digest, require
import repair_replay as prior
from span_window import _bind

CASE = ('lane0/0025', 429, '.disputed.json', 855,
        'cb6b64f14f474d599d84e0294455e3ae3950bad187eb6f1462f8244959eb7ca1')
TRACES = {
    'original': 'f068683fc28f1caf1229f58cdbc19beeb2a43eda86754bdf287367313494fd32',
    'accepted': 'c74df37f449b1ded10bb8b470bc35dea80dbb709ae6925da22c381b6eefcfb8b',
}
GRID = 'ba0b7a1f582f9969ddee807329400dcc1e81d3761ac3f316611fe6199b3734e7'

SUPPRESSION = ('lane1/0108', 318, '.disputed.json', 476,
               '73b1dd631891d6eea69a608f6be61e0b0f6ac963f671ec6f6d42c5870976e758')
SUPPRESSION_TRACE = 'c1e8560cda8bc17c87e2cc0ec667680eb65eea2dca6b0c54af4f55df694dde4c'

SUPPRESSION_GRID = 'f871b068df962b5a8ef65c6644390c79fb28556a6afda37f6ffa603ab43a10f2'

FULL = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { replay } from './bench/rust/policy_probe.ts'
const {work, deal, original, choices, checked, disputed} = JSON.parse(readFileSync(0, 'utf8'))
const judges = ['audit','reference'].map(mode => auditor(work,mode))
const expand = (moves,n) => [...replay(work, Array(work.games).fill(moves), deal, n)]
const compact = rows => rows.filter(r => r.type === 'step' &&
  !(r.step > 0 && r.actions.length === 1 && r.actions[0].kind === 'continue')).map(r => r.choice)
function emit(label, rows) {
  console.log(JSON.stringify([label, rows.map(r => JSON.stringify(r)).join('\n')+'\n']))
}
for (const judge of judges) {
  assert.deepEqual(judge({deal,choices:original,complete:true}),disputed)
  assert.deepEqual(judge({deal,choices,complete:true}),checked)
}
const retired = expand(original)
emit('original',retired)
"""

HOST_CHOICES = FULL + r"""
const start = compact(retired.filter(r => r.step < 78))
for (const plan of [[1],[0,0,0],[0,0,1],[0,1,0],[0,1,1]]) {
  const rows = expand([...start, ...plan, ...Array(42).fill(0)], 89)
  const moves = compact(rows)
  assert.deepEqual(moves.slice(start.length, start.length + plan.length), plan)
  const verdicts = judges.map(judge => judge({deal,choices:moves,complete:false}))
  assert.deepEqual(verdicts[0], verdicts[1])
  assert.ok(verdicts[0].steps >= 89)
  emit(plan.join('-'), rows)
}
"""

ORACLE = FULL + r"""
emit('accepted',expand(choices))
const step = (rows,n) => rows.find(row => row.step === n)
assert.deepEqual(step(retired,545).actions.map(a => a.card ?? a.mode), ['hq.ice.0','hq.ice.1','rd.ice.2','decline'])
assert.deepEqual(step(retired,548).actions.map(a => a.id ?? a.mode), ['konjin','diviner','decline'])
const start = compact(retired.filter(r => r.step < 545))
assert.deepEqual(start,original.slice(0,start.length))
// Decline at index n, or replace one ice and choose among the remaining n-1.
// Replacing the last piece ends the prompt automatically.
function* plans(n, a=[]) {
  yield n ? [...a,n] : a
  for(let i=0;i<n;i++)yield* plans(n-1,[...a,i])
}
for (const target of [0,2]) {
  for (const install of [0,1,2]) {
    for (const trash of (install===2?[[]]:plans(target?3:2))) {
      const moves = [...start,target,2,install,...trash,...Array(32).fill(0)]
      const rows = expand(moves,558)
      const used = compact(rows)
      assert.deepEqual(used,moves.slice(0,used.length))
      assert.equal(step(rows,545).choice,target)
      assert.equal(step(rows,548).choice,install)
      const verdicts = judges.map(judge => judge({deal,choices:used,complete:false}))
      assert.deepEqual(verdicts[0],verdicts[1])
      assert.ok(verdicts[0].steps >= 558)
      emit([target,install,trash.join('')].join('-'),rows)
    }
  }
}
"""


def inputs(attempt):
    jobs, course, scripts = cache._inputs(attempt)
    job, = (j for j in jobs if j['name'] == 'cache-b')
    files, window, archive = actor.published_window.read(attempt, job)
    cache._review(files, window, job, course, scripts)
    case = _bind(prior.load, stride=cache)(job['name'], files, window, CASE)
    stem, deal, suffix, steps, _ = CASE
    dispute = json.loads(files[stem+'.disputes.json'])[str(deal)]
    case['disputed'] = dispute['referee']
    require(case['disputed']['steps'] == steps and case['checked']['steps'] == 964
            and dispute['digest'] != case['disputed']['digest'], 'Different encounter')
    audit = json.loads(files[stem+'.audit.json'])
    original = json.loads(files[stem+suffix])
    accepted = json.loads(files[stem+'.choices.json'])
    require(audit['replayed'] == [deal] and len(original) == len(accepted) == 432
            and [i for i in range(432) if original[i] != accepted[i]] == [deal], 'Unexpected recovery')
    checked = audit['checked']
    old = checked.copy()
    old[deal] = case['disputed']
    return archive, case, files[stem+'.json'], {'original': (original, old), 'accepted': (accepted, checked)}


def expanded(exe, bun, case):
    grid, full, samples = {}, {}, 0
    # Keep one expanded trace at a time and discard after matching the actor.
    with subprocess.Popen([bun, '--no-env-file', '--no-install', '--eval', ORACLE],
                          cwd=prior.ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            child.stdin.write(json.dumps(case).encode())
            child.stdin.close()
            for line in child.stdout:
                label, text = json.loads(line)
                require(label not in full and label not in grid, 'Duplicate encounter trace')
                tape = text.encode()
                if label in TRACES:
                    require(digest(tape) == TRACES[label], 'Changed full trajectory')
                    steps = case['steps'] if label == 'original' else case['checked']['steps']
                    full[label] = prior.verify([exe], tape, steps, True)
                else:
                    result = prior.verify([exe], tape, 558, False)
                    grid[label] = result['sha256']
                    samples += result['samples']
            require(child.wait(timeout=15) == 0, 'TypeScript encounter check failed')
        finally:
            if child.poll() is None:
                child.kill()
    require(full.keys() == TRACES.keys() and len(grid) == 44
            and digest(json.dumps(grid, sort_keys=True).encode()) == GRID, 'Changed replacement branches')
    return dict(full=full, branches=len(grid), steps=558*len(grid), samples=samples, grid=GRID)


def suppression(exe, bun, attempt):
    """E1054. An audit disagreement can leave the entire action tape unchanged."""
    jobs, course, scripts = cache._inputs(attempt)
    job, = (j for j in jobs if j['name'] == 'cache-b')
    files, window, archive = actor.published_window.read(attempt, job)
    cache._review(files, window, job, course, scripts)
    case = _bind(prior.load, stride=cache)(job['name'], files, window, SUPPRESSION)
    stem, deal, suffix, steps, _ = SUPPRESSION
    dispute = json.loads(files[stem+'.disputes.json'])[str(deal)]
    case['disputed'] = dispute['referee']
    audit = json.loads(files[stem+'.audit.json'])
    choices = json.loads(files[stem+'.choices.json'])
    require(case['checked'] == case['disputed'] and case['checked']['steps'] == steps
            and dispute['digest'] != case['checked']['digest'] and audit['replayed'] == [deal]
            and len(choices) == 432 and json.loads(files[stem+suffix]) == choices,
            'Expected unchanged actions after recovery')
    raw = subprocess.check_output([bun, '--no-env-file', '--no-install', '--eval', HOST_CHOICES],
                                  cwd=prior.ROOT, input=json.dumps(case).encode())
    (label, text), *branches = (json.loads(line) for line in raw.splitlines())
    tape = text.encode()
    require(label == 'original' and digest(tape) == SUPPRESSION_TRACE, 'Changed encounter replay')
    result = prior.verify([exe], tape, steps, True)
    grid = {}
    samples = 0
    for key, branch in branches:
        require(key not in grid, 'Duplicate suppression branch')
        checked = prior.verify([exe], branch.encode(), 89, False)
        grid[key] = checked['sha256']
        samples += checked['samples']
    require(len(grid) == 5 and digest(json.dumps(grid, sort_keys=True).encode()) == SUPPRESSION_GRID,
            'Changed host choices')
    group = actor.replay(exe, files[stem+'.json'], choices, audit['checked'])
    return dict(archive=archive, deal=deal, full=result, group=group, grid=SUPPRESSION_GRID,
                branches=len(grid), samples=samples)


def main(args):
    exe = args.exe.resolve(strict=True)
    actor.pinned(exe, args.sha256)
    if args.suppression:
        result = suppression(exe, args.bun.resolve(strict=True), args.attempt)
        actor.pinned(exe, args.sha256)
        print(json.dumps(dict(actor=args.sha256, **result)))
        return
    archive, case, data, batches = inputs(args.attempt)
    groups = {name: actor.replay(exe, data, *batch) for name, batch in batches.items()}
    expanded_paths = expanded(exe, args.bun.resolve(strict=True), case)
    actor.pinned(exe, args.sha256)
    print(json.dumps(dict(actor=args.sha256, archive=archive, groups=groups, **expanded_paths)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--sha256', required=True)
    parser.add_argument('--bun', type=Path, required=True)
    parser.add_argument('--suppression', action='store_true')
    main(parser.parse_args())
