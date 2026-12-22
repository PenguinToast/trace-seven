/** E1502. Where do the unoffered Runner events stop in the actual turn? */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { openEngine, replay, type Check } from './catalog_oracle.ts'
import { registration } from './expanded_catalog.ts'

const [dir, input] = process.argv.slice(2)
const engine = await openEngine(dir)
const raw = JSON.parse(readFileSync(input, 'utf8'))
const servers = ['hq', 'rd', 'archives']
const events = new Set<string>(raw.events)
assert.equal(events.size, 9)
for (const id of events) {
  const rule = engine.registry[id].playRestriction
  assert.equal(engine.catalog.cards[id].type, 'event')
  assert.equal(typeof rule, 'function')
  // Check the actual release callbacks independently of wording or AI annotations.
  for (let mask = 0; mask < 8; mask++) {
    const flags = Object.fromEntries(servers.flatMap((s, i) => mask & (1 << i) ? [['success:' + s, true]] : []))
    assert.equal(Reflect.apply(rule!, undefined, [{ flags }]) === undefined, mask === 7, id)
  }
}
const pairs = (raw.pairs as unknown[]).map(p => registration(p, engine.catalog, engine.lists, engine.ext.map))
assert.deepEqual(JSON.parse(JSON.stringify(pairs)), raw.pairs)
type Turn = { round: number, opening: boolean, clicks: number, start: number, best: number, menus: number }
const turns: Turn[][] = []
function observer(i: number): Check {
  const records: Turn[] = []
  const seen: Record<string, number> = {}
  let cursor = 0, successes = 0, prior = -1
  return {
    choose() { return raw.choices[i][cursor++] },
    observe(g, v, choice) {
      // observe runs AFTER apply. Use the previous public flags with the
      // pre-action view. No raw event-log projection or private zone.
      const before = successes
      successes = servers.filter(s => g.flags['success:' + s]).length
      if (v.phase !== 'action' || v.window || v.run || v.side !== 'runner' ||
          v.active !== 'runner' || v.actions.length < 2 || v.runner.clicks < 1) return
      const opening = v.turn !== prior
      prior = v.turn
      const present = new Set<string>()
      for (const { id } of v.runner.hand) if (id && events.has(id)) present.add(id)
      if (!present.size) return
      for (const id of present) {
        seen[id] = (seen[id] ?? 0) + 1
        assert.ok(!v.actions.some(a => a.kind === 'play' && a.id === id))
      }
      assert.ok(v.actions[choice])
      const last = records.at(-1)
      if (!last || last.round !== prior) records.push({
        round: prior, opening, clicks: v.runner.clicks, start: before, best: before, menus: 1,
      })
      else {
        last.best = Math.max(last.best, before)
        last.menus++
      }
    },
    finish() {
      assert.deepEqual(seen, raw.hands[i])
      assert.ok(records.length)
      if (turns.length === i) {
        assert.equal(cursor, raw.choices[i].length)
        turns.push(records)
      } else assert.deepEqual(turns[i], records)
    },
  }
}
const result = await replay(engine, pairs.map(p => [p.corp, p.runner]), {
  seeds: pairs.map(p => p.seed), start: observer,
})
assert.ok('choices' in result)
assert.deepEqual(result.choices, raw.choices)
assert.deepEqual(result.checked, raw.ends)
console.log(JSON.stringify(turns))
