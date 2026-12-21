"""E914. Measure the cost of next-click previews in the E890 verifier.

From the operator game/ run python -IB PATH/audit_offers.py E859_ATTEMPT
--round 128. Use --width 16 for a pilot. No access to the live worker,
no cached verdict writes, and no changes to any production or scoring tree.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import relay_referee as relay
import verified_referee as ref
from verified_referee import digest, identity, read, replace, require

FIELD = Path('.neural/relay-field-e859')
WINDOWS = 'cb1d8e6564e655e49d30cead359750a1cbbd12f42651caa4b62244d7bd93c244'


def source():
    frozen = FIELD/ref.BASE
    require(frozen.resolve(strict=True) == frozen.absolute(), 'Unexpected frozen evaluator')
    base = {p.relative_to(frozen).as_posix(): read(p) for p in frozen.rglob('*')
            if p.suffix in {'.ts', '.json'} and p.relative_to(frozen).as_posix() not in ref.EXCLUDE}
    require(identity({k: digest(v) for k, v in base.items()}) == ref.SOURCE, 'Changed E859 source')
    direct = ref.project(base)
    require(identity({k: digest(v) for k, v in direct.items()}) == ref.CANDIDATE, 'Changed E890 overlay')
    return direct


def instrument(files):
    """Change one private projection site. Leave next-click validation and actual moves alone."""
    key = 'engine/match.ts'
    code = replace(files[key], b'    const next = viewer === side ? this.nextClicks(side) : undefined',
                   b"""    const omitted = auditOffers.skip && this.headless && viewer === d.side &&
      this.manualWindows.corp && this.manualWindows.runner
    if (omitted) auditOffers.skipped++
    const next = !omitted && viewer === side ? this.nextClicks(side) : undefined
    if (next?.length) auditOffers.menus++""")
    return files | {key: code+b'\nexport const auditOffers = { skip: false, skipped: 0, menus: 0 }\n'}


# Both arms share one hot module. Only the synchronous replay is timed.
BENCH = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { auditLabels } from './engine/messages.ts'
import { auditOffers } from './engine/match.ts'

assert.equal(process.versions.bun, '1.4.4')
auditLabels.render = false
const width = Number(process.argv[2])
const groups = JSON.parse(readFileSync('tapes.json', 'utf8'))
for (const [tape, { spec, choices, checked }] of groups.entries()) {
  assert(spec.games === 432 && choices.length === 432 && checked.length === 432 &&
    spec.forced_passes && spec.current_links && !spec.structured_runs && !spec.linked_choices)
  const check = auditor(spec)
  let steps = 0, rows = 0, menus = 0, faster = 0
  const cpu = [0, 0], elapsed = [0, 0], byLead = [[0, 0], [0, 0]]
  for (let i = -8; i < width; ++i) {
    const deal = ((432 + i) * 19) % 432
    const request = { deal, choices: choices[deal], complete: true }
    const lead = (i + tape) & 1
    const times = [0, 0]
    for (const arm of [lead, 1-lead]) {
      auditOffers.skip = !!arm
      auditOffers.skipped = auditOffers.menus = 0
      const before = process.cpuUsage()
      const start = performance.now()
      const verdict = check(request)
      const seconds = (performance.now() - start)/1000
      const cost = process.cpuUsage(before)
      assert.deepEqual(verdict, checked[deal])
      assert.equal(verdict.steps, verdict.passes + request.choices.length)
      assert.equal(auditOffers.skipped, arm * request.choices.length)
      if (arm) assert.equal(auditOffers.menus, 0)
      if (i < 0) continue
      times[arm] = seconds
      elapsed[arm] += seconds
      byLead[lead][arm] += seconds
      cpu[arm] += (cost.user + cost.system)/1e6
      menus += auditOffers.menus
    }
    if (i < 0) continue
    faster += Number(times[1] < times[0])
    rows += request.choices.length
    steps += checked[deal].steps
  }
  assert(menus > 0)
  console.log(JSON.stringify({ seed: spec.seed, width, menus, steps, rows, elapsed, cpu, byLead, faster }))
}
"""


def run(attempt, index, width, *, overlay=instrument, bench=BENCH):
    require(attempt.resolve(strict=True) == attempt and attempt.parent == Path.cwd()/'.neural/cloud-relay-e859'
            and 0 <= index < 240 and 1 <= width <= 432, 'Expected a published E859 update')
    if sys.platform == 'win32':
        bun, sha = Path('.neural/runtime/node_modules/@oven/bun-windows-x64/bin/bun.exe'), WINDOWS
    else:
        bun, sha = Path('.neural/cloud-a/bun'), relay.RUNTIME
    require(digest(bun.read_bytes()) == sha, 'Unexpected Bun runtime')
    files = overlay(source())
    batches = relay.accepted(attempt, index)
    with TemporaryDirectory(dir=FIELD.absolute().parent) as tmp:
        root = Path(tmp)
        for key, data in files.items():
            path = root/key
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        (root/'run.mjs').write_text(bench, encoding='utf8')
        groups = []
        for proof, raw, choices, checked in batches:
            print(proof['job'], proof['update'], proof['marker'], proof['counts'], flush=True)
            groups.append(dict(spec=json.loads(raw), choices=choices, checked=checked))
        (root/'tapes.json').write_bytes(relay.encode(groups))
        subprocess.run([bun.absolute(), 'run.mjs', str(width)], cwd=root, check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--round', type=int, required=True)
    parser.add_argument('--width', type=int, default=432)
    args = parser.parse_args()
    run(args.attempt.absolute(), args.round, args.width)
