"""E936. Check and time the private compact board against E914.

Run from operator game/ with training Python -IB, CUDA hidden and a single
BLAS thread. No contact with the live worker and no write to its receipts.
"""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import audit_offers as prior
from verified_referee import GAME, read, replace


def instrument(files):
    key = 'bench/rust/audit_faces.ts'
    files = prior.instrument(files)
    files[key] = read(GAME/key).replace(b'\r\n', b'\n')
    match = files['engine/match.ts']
    # Keep the normal wire keys, action order, optional flags, and all
    # validation in apply(). Never shortcut the other projection paths.
    flags = match[match.index(b'    if (viewer === side && side === d.side && this.canKeepTurnPass(d))'):
                  match.index(b'    const view: View = {', match.index(b'  project(viewer: Viewer'))]
    before = b'    const active = this.activeCards()\n    const { face, pile, player, suppressed } = boardView(this, viewer, active)'
    code = b"""    if (auditFaces.enabled && this.headless && this.manualWindows.corp && this.manualWindows.runner &&
        viewer === d.side && !this.winner && includeDeck && !d.focus && !this.accessing) {
      auditFaces.used++
      const decision = decisionView(this, d, viewer, () => { throw Error('Unexpected focus') },
        this.reveal, this.wireGeneration)
""" + flags + b"""      return {
        side: viewer, active: this.active, decision: d.side, phase: d.phase, window: d.window,
        turn: this.turn, decklist: this.lists[viewer], log: [], run: r && runView(this, r),
        ...(viewer === 'runner' && this.active === 'runner' && !this.heist && {
          centralRuns: centralIds.filter(id => this.flags['success:' + id]),
          ...(this.flags.success && { successfulRun: true as const }),
        }),
        ...decision, ...compactBoard(this, viewer),
      }
    }
"""
    files['engine/match.ts'] = (b"import { compactBoard } from '../bench/rust/audit_faces.ts'\n" +
        replace(match, before, code+before) + b'\nexport const auditFaces = { enabled: false, used: 0 }\n')
    return files


# Establish action equivalence at each eligible menu of the warmup games.
# Both timed arms also check full ordered game commitments from the original
# independent reference. They skip next-click previews identically.
BENCH = r"""
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { auditor } from './bench/rust/audit.ts'
import { auditLabels } from './engine/messages.ts'
import { auditOffers, auditFaces, Match } from './engine/match.ts'

assert.equal(process.versions.bun, '1.4.4')
auditLabels.render = false
auditOffers.skip = true
const width = Number(process.argv[2])
const groups = JSON.parse(readFileSync('tapes.json', 'utf8'))
const reference = Match.prototype.project
function parity(...args) {
  const prior = auditFaces.used
  const view = reference.apply(this, args)
  if (auditFaces.used !== prior) {
    auditFaces.enabled = false
    const full = reference.apply(this, args)
    auditFaces.enabled = true
    assert.deepStrictEqual(view.actions, full.actions)
    assert.deepStrictEqual(view.run, full.run)
    assert.deepStrictEqual(view.corp.hand.map(f => [f.uid, f.id]), full.corp.hand.map(f => [f.uid, f.id]))
    assert.deepStrictEqual(view.runner.hand.map(f => [f.uid, f.id]), full.runner.hand.map(f => [f.uid, f.id]))
  }
  return view
}
for (const [tape, { spec, choices, checked }] of groups.entries()) {
  assert(spec.games === 432 && choices.length === 432 && checked.length === 432 &&
    spec.forced_passes && spec.current_links && !spec.structured_runs && !spec.linked_choices)
  const check = auditor(spec)
  let steps = 0, rows = 0, reduced = 0, faster = 0
  const cpu = [0, 0], elapsed = [0, 0], byLead = [[0, 0], [0, 0]]
  Match.prototype.project = parity
  for (let i = -12; i < width; ++i) {
    if (i === -8) Match.prototype.project = reference
    const deal = ((432 + i) * 19) % 432
    const request = { deal, choices: choices[deal], complete: true }
    const lead = (i + tape) & 1
    const times = [0, 0]
    for (const arm of [lead, 1-lead]) {
      auditFaces.enabled = !!arm
      auditFaces.used = auditOffers.skipped = auditOffers.menus = 0
      const before = process.cpuUsage()
      const start = performance.now()
      const verdict = check(request)
      const seconds = (performance.now() - start)/1000
      const cost = process.cpuUsage(before)
      assert.deepEqual(verdict, checked[deal])
      assert.equal(verdict.steps, verdict.passes + request.choices.length)
      assert.equal(auditOffers.menus, 0)
      assert.equal(auditOffers.skipped + (i < -8 ? 0 : auditFaces.used), request.choices.length)
      assert.equal(!!auditFaces.used, !!arm)
      if (i < 0) continue
      times[arm] = seconds
      elapsed[arm] += seconds
      byLead[lead][arm] += seconds
      cpu[arm] += (cost.user + cost.system)/1e6
      reduced += auditFaces.used
    }
    if (i < 0) continue
    faster += Number(times[1] < times[0])
    rows += request.choices.length
    steps += checked[deal].steps
  }
  console.log(JSON.stringify({ seed: spec.seed, width, reduced, steps, rows, elapsed, cpu, byLead, faster }))
}
"""


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('--round', type=int, required=True)
    parser.add_argument('--width', type=int, default=108)
    args = parser.parse_args()
    prior.run(args.attempt.absolute(), args.round, args.width, overlay=instrument, bench=BENCH)
