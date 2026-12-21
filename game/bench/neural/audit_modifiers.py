"""E952. Compare E936 to a per-game filter for absent modifier keys.

From operator game/ run the linked script with training Python -IB,
CUDA_VISIBLE_DEVICES=-1 and one BLAS thread. On the Windows desktop use
--cpu-mask 0x50 to limit this process and Bun to two performance CPUs.
Authenticate the frozen E859 evaluator and four learner tapes, then
replay both arms in the same isolated Bun process. No worker changes.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import audit_faces
import audit_offers
from verified_referee import replace


def instrument(source):
    """Index possibilities at construction. Never cache active cards or values."""
    files = audit_faces.instrument(source)
    key = 'engine/match.ts'
    # No restore/scenario path. Both registered decks, including identities,
    # go through makePiece. Snapshots preserve the underlying print. In the
    # pinned engine def() only suppresses parts of registry[p.id]. A change
    # to an active source, side, host, blanking or run never removes a key.
    match = replace(files[key], b'  private uidIndex = 0',
                    b'  private auditModifierKeys?: Set<string>\n  private uidIndex = 0')
    match = replace(match, b'    this.corp = this.player(corp, spec?.setup?.corp?.scoredAgenda)',
                    b"""    if (auditMods.enabled && this.headless && !scenario && !puzzle)
      this.auditModifierKeys = new Set(Object.getOwnPropertyNames(Object.prototype))
    this.corp = this.player(corp, spec?.setup?.corp?.scoredAgenda)""")
    match = replace(match, b"    if (!registry[id]) throw Error('Unsupported card: ' + id)",
                    b"""    if (!registry[id]) throw Error('Unsupported card: ' + id)
    if (this.auditModifierKeys) {
      const mods = registry[id].mod
      if (mods) {
        const parent = Object.getPrototypeOf(mods)
        if (parent !== Object.prototype && parent !== null) throw Error('Unknown modifier prototype')
        for (const key of Object.getOwnPropertyNames(mods)) this.auditModifierKeys.add(key)
      }
    }""")
    # Run after all special cases. Real sources still use the exact ordinary
    # ordering, callbacks, observer and persistent-effect checks for any key
    # that could occur. Untimed games also check every negative at the call.
    loop = b'    for (const p of modifierSources(this, key, side)) {'
    match = replace(match, loop, b"""    auditMods.calls++
    if (this.auditModifierKeys && !this.auditModifierKeys.has(key)) {
      if (auditMods.verify) {
        for (const p of modifierSources(this, key, side)) {
          if (def(p).mod?.[key] !== undefined) throw Error('Excluded live modifier ' + key)
        }
      }
      auditMods.skipped++
      return total
    }
""" + loop)
    files[key] = match + b'\nexport const auditMods = { enabled: false, verify: false, calls: 0, skipped: 0 }\n'
    return files


BENCH = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { auditLabels } from './engine/messages.ts'
import { auditOffers, auditFaces, auditMods } from './engine/match.ts'

assert.equal(process.versions.bun, '1.4.4')
auditLabels.render = false
auditOffers.skip = auditFaces.enabled = true
const width = Number(process.argv[2])
const groups = JSON.parse(readFileSync('tapes.json', 'utf8'))
assert.equal(groups.length, 4)
for (const [tape, { spec, choices, checked }] of groups.entries()) {
  assert(spec.games === 432 && choices.length === 432 && checked.length === 432 &&
    spec.forced_passes && spec.current_links && !spec.structured_runs && !spec.linked_choices)
  const check = auditor(spec)
  const cpu = [0, 0], elapsed = [0, 0], byLead = [[0, 0], [0, 0]], cpuByLead = [[0, 0], [0, 0]]
  let rows = 0, steps = 0, calls = 0, skipped = 0, verified = 0, faster = 0
  for (let i = -12; i < width; ++i) {
    const deal = ((432+i)*19) % 432
    const request = { deal, choices: choices[deal], complete: true }
    const lead = (i + tape) & 1
    const times = [0, 0], counts = [0, 0], used = [0, 0]
    for (const arm of [lead, 1-lead]) {
      auditMods.enabled = !!arm
      auditMods.verify = i < -8
      auditMods.calls = auditMods.skipped = auditFaces.used = auditOffers.skipped = auditOffers.menus = 0
      const before = process.cpuUsage()
      const start = performance.now()
      const verdict = check(request)
      const seconds = (performance.now() - start)/1000
      const cost = process.cpuUsage(before)
      assert.deepStrictEqual(verdict, checked[deal])
      assert.equal(verdict.steps, verdict.passes + request.choices.length)
      assert.equal(auditOffers.menus, 0)
      assert.equal(auditOffers.skipped + auditFaces.used, request.choices.length)
      assert.equal(!!auditMods.skipped, !!arm)
      counts[arm] = auditMods.calls
      used[arm] = auditFaces.used
      if (auditMods.verify) verified += auditMods.skipped
      if (i < 0) continue
      times[arm] = seconds
      elapsed[arm] += seconds
      byLead[lead][arm] += seconds
      const cpuSeconds = (cost.user + cost.system)/1e6
      cpu[arm] += cpuSeconds
      cpuByLead[lead][arm] += cpuSeconds
      skipped += auditMods.skipped
    }
    assert.equal(counts[0], counts[1])
    assert.equal(used[0], used[1])
    if (i < 0) continue
    calls += counts[0]
    faster += Number(times[1] < times[0])
    rows += request.choices.length
    steps += checked[deal].steps
  }
  assert(verified > 0 && calls >= skipped && skipped > 0)
  console.log(JSON.stringify({ seed: spec.seed, width, steps, rows, calls, skipped, verified,
    elapsed, cpu, byLead, cpuByLead, faster }))
}
"""


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--round', type=int, required=True)
    parser.add_argument('--width', type=int, default=96)
    parser.add_argument('--cpu-mask', type=lambda v: int(v, 0))
    args = parser.parse_args()
    if not 1 <= args.width <= 420:
        parser.error('Reserve twelve distinct games for validation and warmup')
    if args.cpu_mask is not None:
        from circuit_panels import place_scorer
        print(place_scorer(args.cpu_mask), flush=True)
    audit_offers.run(args.attempt.absolute(), args.round, args.width, overlay=instrument, bench=BENCH)
