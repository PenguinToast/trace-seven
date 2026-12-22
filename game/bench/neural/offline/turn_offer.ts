/** E1512. First late Runner event offer on a verified ordinary trajectory.
 * bun turn_offer.ts RULES_DIR TAPE.json
 */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import type { Side, View } from '../../../types.ts'
import { openEngine, replay, type Check } from './catalog_oracle.ts'
import { registration } from './expanded_catalog.ts'

type Offer = { index: number, turn: number, menu: number, actions: number[] }

// The index counts observations across both seats. Only automatic passes
// are absent from the policy tape. The observer receives the pre-move view.
export function firstOffer(events: ReadonlySet<string>) {
  const held = new Map<string, string>()
  let turn = -1, menu = 0
  function observe(v: View, index: number): Offer | null {
    if (v.side !== 'runner' || v.active !== 'runner') return null
    // Also check non-main Runner views, including passes. Leaving the
    // grip and coming back with a fresh handle cannot restore eligibility.
    if (turn === v.turn) for (const [uid, id] of held) {
      if (!v.runner.hand.some(f => f.uid === uid && f.id === id)) held.delete(uid)
    }
    if (v.phase !== 'action' || v.window || v.run || v.actions.length < 2 || v.runner.clicks < 1) return null
    if (turn !== v.turn) {
      turn = v.turn
      menu = 0
      held.clear()
      if (v.runner.clicks >= 3) for (const { uid, id } of v.runner.hand) {
        if (id && events.has(id)) held.set(uid, id)
      }
    }
    menu++
    if (!held.size) return null
    const actions: number[] = []
    const offered = new Set<string>()
    for (const [i, a] of v.actions.entries()) {
      if (a.kind !== 'play' || !a.id || !events.has(a.id)) continue
      offered.add(a.id)
      if (menu >= 3 && a.card && held.get(a.card) === a.id) actions.push(i)
    }
    // A print already playable on an earlier main is ineligible. Retire
    // all copies together only after collecting simultaneous offers.
    for (const [uid, id] of held) if (offered.has(id)) held.delete(uid)
    return actions.length ? { index, turn, menu, actions } : null
  }
  return observe
}

if (import.meta.main) {
  const [dir, source, ...extra] = process.argv.slice(2)
  assert.ok(dir && source && !extra.length)
  const engine = await openEngine(dir)
  const raw = JSON.parse(readFileSync(source, 'utf8'))
  assert.ok(Array.isArray(raw.pairs) && raw.pairs.length && raw.pairs.length === raw.choices.length &&
            raw.pairs.length === raw.ends.length)
  const pairs = (raw.pairs as unknown[]).map(p => registration(p, engine.catalog, engine.lists, engine.ext.map))
  assert.deepEqual(JSON.parse(JSON.stringify(pairs)), raw.pairs)
  const events = new Set(Object.values(engine.catalog.cards).filter(c => c.type === 'event').map(c => c.id))
  const offers: (Offer | null)[] = []
  let priorPasses: [number, Side][] | undefined
  function observer(i: number): Check {
    const detect = firstOffer(events)
    const passes: [number, Side][] = []
    let offer: Offer | null = null
    let index = 0
    return {
      choose() {
        const choice = raw.choices[i][index]
        assert.ok(Number.isSafeInteger(choice) && choice >= 0)
        return choice
      },
      observe(_g, v, selected) {
        offer ??= detect(v, index)
        if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
          assert.equal(selected, 0)
          passes.push([index, v.side])
        } else {
          assert.equal(selected, raw.choices[i][index++])
        }
      },
      finish() {
        assert.equal(index, raw.choices[i].length)
        assert.equal(passes.length, raw.ends[i].passes)
        assert.equal(index + passes.length, raw.ends[i].steps)
        if (offers.length === i) {
          offers.push(offer)
          priorPasses = passes
        } else {
          assert.deepEqual(offer, offers[i])
          assert.deepEqual(passes, priorPasses)
          priorPasses = undefined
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
  assert.equal(offers.length, pairs.length)
  assert.equal(priorPasses, undefined)
  console.log(JSON.stringify({ offers }))
}
