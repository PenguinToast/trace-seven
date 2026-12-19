/** First pre-action view for each seat in E475 ordinary training deals.
 * Read just the spec and the accepted Corp opening choices on stdin. No
 * winners, later actions, word labels or policy weights cross this boundary.
 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { Match } from '../../engine.ts'
import type { Workload } from '../rust/audit.ts'
import { policyObservation, RunHistory, validProfile, words } from '../rust/tensor.ts'

const { spec, corp }: { spec: Workload; corp: number[] } = JSON.parse(readFileSync(0, 'utf8'))
assert(endianness() === 'LE' && validProfile(spec) && spec.current_links && spec.forced_passes &&
  !spec.structured_runs && !spec.linked_choices && spec.games === 432 && spec.pairs.length === 432 &&
  corp.length === 430)
const rows: Buffer[] = []
for (let i = 0; i < corp.length; i++) {
  const [c, r] = spec.pairs[i]
  const game = new Match(spec.seed + '/' + i, c, r, undefined, undefined, false,
    c.format === r.format ? c.format : undefined,
    { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
  for (const side of ['corp', 'runner'] as const) {
    assert.equal(game.actingSeat, side)
    const view = game.project(side)
    assert.equal(view.phase, 'mulligan')
    assert.deepEqual(view.actions.map(a => a.kind), ['keep', 'mulligan'])
    const list = side === 'corp' ? r.cards : c.cards
    const packed = words(policyObservation(view, list, undefined, spec, new RunHistory()))
    rows.push(Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength))
    // The Runner sees the result only through the Runner projection.
    if (side === 'corp') {
      assert(corp[i] === 0 || corp[i] === 1)
      game.apply(side, view.actions[corp[i]].key)
    }
  }
}
process.stdout.write(Buffer.concat(rows))
