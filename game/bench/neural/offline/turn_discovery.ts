/** E1503. Which initially blocked events become legal during a Runner turn?
 * Usage: bun turn_discovery.ts RULES_DIR TAPE.json. The observer cannot
 * affect a move. Only the supplied indices drive either replay.
 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import type { View } from '../../../types.ts'
import { openEngine, replay, type Check } from './catalog_oracle.ts'
import { registration } from './expanded_catalog.ts'

type Turn = {
  round: number
  clicks: number
  menus: number
  hand: string[]
  offered: string[]
  found: Record<string, number>
  used: Record<string, number>
}

// Index first offers and first selections by voluntary main menu, starting
// at one. A play first offered on menu two and used on menu three is an
// early discovery. Keep zero-exposure turns and games in the denominator.
export function discovery(events: ReadonlySet<string>) {
  const turns: Turn[] = []
  const held = new Map<string, string>()
  function observe(v: View, selected: number) {
    if (v.side !== 'runner' || v.active !== 'runner') return
    const turn = turns.at(-1)
    const opening = turn?.round !== v.turn
    // Check every Runner view, including forced passes and intervening
    // windows. A card returning to the grip receives a new handle.
    if (!opening) for (const [uid, id] of held) {
      if (!v.runner.hand.some(f => f.uid === uid && f.id === id)) held.delete(uid)
    }
    if (v.phase !== 'action' || v.window || v.run || v.actions.length < 2 || v.runner.clicks < 1) return
    assert.ok(v.actions[selected])
    if (opening) {
      held.clear()
      for (const { uid, id } of v.runner.hand) {
        if (id && events.has(id)) held.set(uid, id)
      }
      const offered = new Set<string>()
      for (const a of v.actions) {
        if (a.kind === 'play' && a.id && events.has(a.id)) offered.add(a.id)
      }
      turns.push({
        round: v.turn, clicks: v.runner.clicks, menus: 1,
        hand: [...new Set(held.values())].sort(), offered: [...offered].sort(),
        found: Object.create(null), used: Object.create(null),
      })
      for (const [uid, id] of held) if (offered.has(id)) held.delete(uid)
      return
    }
    assert.ok(turn)
    turn.menus++
    for (const [index, a] of v.actions.entries()) {
      if (a.kind !== 'play' || !a.id || !a.card || held.get(a.card) !== a.id) continue
      turn.found[a.id] ??= turn.menus
      if (selected === index) turn.used[a.id] ??= turn.menus
    }
  }
  return { turns, observe }
}

if (import.meta.main) {
  const [dir, source, ...extra] = process.argv.slice(2)
  assert.ok(dir && source && !extra.length)
  const engine = await openEngine(dir)
  const raw = JSON.parse(readFileSync(source, 'utf8'))
  assert.ok(Array.isArray(raw.pairs) && raw.pairs.length && raw.pairs.length === raw.choices.length)
  const pairs = (raw.pairs as unknown[]).map(p => registration(p, engine.catalog, engine.lists, engine.ext.map))
  assert.deepEqual(JSON.parse(JSON.stringify(pairs)), raw.pairs)
  const events = new Set(Object.values(engine.catalog.cards).filter(c => c.type === 'event').map(c => c.id))
  const turns: Turn[][] = []
  function observer(i: number): Check {
    const trace = discovery(events)
    let cursor = 0
    return {
      choose() {
        const choice = raw.choices[i][cursor++]
        assert.ok(Number.isSafeInteger(choice) && choice >= 0)
        return choice
      },
      observe(_g, v, selected) { trace.observe(v, selected) },
      finish() {
        if (turns.length === i) {
          assert.equal(cursor, raw.choices[i].length)
          turns.push(trace.turns)
        } else {
          assert.equal(cursor, 0)
          assert.deepEqual(trace.turns, turns[i])
        }
      },
    }
  }
  const answer = await replay(engine, pairs.map(p => [p.corp, p.runner]), {
    seeds: pairs.map(p => p.seed), start: observer,
  })
  assert.ok('choices' in answer)
  assert.deepEqual(answer.choices, raw.choices)
  assert.deepEqual(answer.checked, raw.ends)
  assert.equal(turns.length, pairs.length)
  console.log(JSON.stringify({ turns, ends: answer.checked }))
}
