/** E1228. Synthetic visibility check for prints with no legal registration.
 * No choices in these positions enter self-play, training or strength panels. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import type { Side } from '../../../types.ts'
import { coverage } from './catalog_coverage.ts'
import { openEngine } from './catalog_oracle.ts'
import { checkVisible } from './catalog_preflight.ts'
import { checkFrame, encoder, profile } from './expanded_catalog.ts'

const [game, ...extra] = process.argv.slice(2)
assert.ok(game && !extra.length)
const { pairs, summary, ext } = await coverage(game)
const { catalog, Match } = await openEngine(game)
const { policyObservation, auditPacker, RunHistory, words } = await encoder(ext)
const { corp, runner } = pairs[0]
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const output = createHash('sha256')

function probe(owner: Side, id?: string, reveal = false) {
  const g = new Match('catalog-visibility-1228', corp, runner, undefined, undefined, false, corp.format, timing)
  const side = owner === 'runner' ? 'corp' : 'runner'
  if (g.actingSeat !== side) {
    const keep = g.project(owner).actions.find(a => a.kind === 'keep')
    assert.ok(keep)
    g.apply(owner, keep.key)
  }
  assert.equal(g.actingSeat, side)
  const p = g[owner].hand[0]
  if (id) {
    assert.equal(catalog.cards[id].side, owner)
    p.id = id
    p.card = catalog.cards[id]
  }
  if (reveal) {
    // A move to discard turns reverse faces back to their fronts.
    // Use the engine's public set-aside zone to preserve the test ID.
    g.move(p, 'other')
    assert.equal(p.id, id)
  }
  const v = g.project(side), other = owner === 'runner' ? runner : corp
  checkVisible(v, ext.map)
  const row = policyObservation(v, other.cards, undefined, profile, new RunHistory())
  const packed = words(row)
  checkFrame(packed, side, v.actions.length)
  const audit = auditPacker(other.cards, profile, new RunHistory())(v, undefined, 0)
  assert.deepEqual(audit.packed, packed)
  if (id) {
    const n = ext.map.index(id)
    const hits = row.board.filter(r => r[0] === n)
    assert.deepEqual(hits.map(r => r[1]), reveal ? [owner === 'corp' ? 11 : 12] : [], id)
  }
  return packed
}

const hidden = { corp: probe('corp'), runner: probe('runner') }
for (const id of summary.omitted) {
  const owner = catalog.cards[id].side
  assert.deepEqual(probe(owner, id), hidden[owner], 'Concealed identity changed policy input ' + id)
  output.update(probe(owner, id, true))
}
console.log(JSON.stringify({ checked: summary.omitted.length, publicFrames: output.digest('hex') }))
