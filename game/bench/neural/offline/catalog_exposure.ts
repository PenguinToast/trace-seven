/** E1490. Count ordinary, voluntary play offers in verified full-pool games.
 * Only use the acting player's visible hand and printed IDs on legal actions.
 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { openEngine, replay, type Check } from './catalog_oracle.ts'
import { registration } from './expanded_catalog.ts'

const [dir, source, ...extra] = process.argv.slice(2)
assert.ok(dir && source && !extra.length)
const engine = await openEngine(dir)
const raw = JSON.parse(readFileSync(source, 'utf8'))
assert.ok(Array.isArray(raw.pairs) && raw.pairs.length === 102 && raw.choices.length === raw.pairs.length)
const pairs = (raw.pairs as unknown[]).map(row => registration(row, engine.catalog, engine.lists, engine.ext.map))
assert.deepEqual(JSON.parse(JSON.stringify(pairs)), raw.pairs)
type Counts = Record<string, [number, number, number]>
const totals: Counts[] = []
function record(i: number): Check {
  const counts: Counts = Object.create(null)
  let cursor = 0
  return {
    choose() {
      return raw.choices[i][cursor++]
    },
    observe(_g, v, selected) {
      if (v.phase !== 'action' || v.window || v.run || v.side !== v.active ||
          v.actions.length < 2 || v[v.side].clicks < 1) return
      const deck = pairs[i][v.side]
      const hand = new Set<string>()
      for (const face of v[v.side].hand) {
        if (face.id && Object.hasOwn(deck.cards, face.id)) hand.add(face.id)
      }
      const offered = new Set<string>()
      for (const a of v.actions) {
        if (a.kind === 'play' && a.id && hand.has(a.id)) offered.add(a.id)
      }
      const move = v.actions[selected]
      for (const id of hand) {
        const c = counts[id] ??= [0, 0, 0]
        c[0]++
        if (offered.has(id)) c[1]++
        if (move.kind === 'play' && move.id === id) c[2]++
      }
    },
    finish() {
      if (totals.length === i) {
        assert.equal(cursor, raw.choices[i].length)
        totals.push(counts)
      } else {
        assert.equal(cursor, 0)
        assert.deepEqual(counts, totals[i])
      }
    },
  }
}
const answer = await replay(engine, pairs.map(p => [p.corp, p.runner]), {
  seeds: pairs.map(p => p.seed), start: record,
})
assert.ok('choices' in answer)
assert.deepEqual(answer.choices, raw.choices)
assert.deepEqual(answer.checked, raw.ends)
assert.equal(totals.length, pairs.length)
console.log(JSON.stringify({ totals, ends: answer.checked }))
