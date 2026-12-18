/** Two Saci on Echo order their payouts before revealing a paid Bloop,
 * returning to a rez group, or derezzing Laboratory's second choice. */
import assert from 'node:assert/strict'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { listenerCounts, reactionCases, runCases } from './reaction_check.ts'

const lab = 'lightning_laboratory', hakarl = 'hakarl_1_0', saci = 'saci'
const seed = 'derez'
const pair: [Deck, Deck] = [
  { name: 'Derez', identity: 'thule_subsea_safety_below', side: 'corp', format: 'open', cards: {
    send_a_message: 3, lightning_laboratory: 3, orbital_superiority: 1, superconducting_hub: 3,
    hakarl_1_0: 3, bloop: 3, echo: 3, hedge_fund: 3, palisade: 3, petty_cash: 3,
    regolith_mining_license: 3, tithe: 3, whitespace: 3, lamplighter: 3, b_1001: 3, anemone: 2,
  } },
  { name: 'Derez payout', identity: 'zahya_sadeghi_versatile_smuggler', format: 'open', side: 'runner', cards: {
    lucky_charm: 3, shred: 3, direct_access: 3, flip_switch: 3, window_of_opportunity: 3, saci: 3,
    afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3, blueberry_diesel: 3,
    borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3,
  } },
]

const deals = [
  { deal: 26, effect: 'bloop', limit: 51, credits: 1 },
  { deal: 161, effect: 'hakarl', limit: 52, credits: 2 },
  { deal: 132, effect: 'group', limit: 107, credits: 2 },
  { deal: 132, effect: 'turnEnd', limit: 129, credits: 2 },
]
const cases = deals.flatMap(deal => [0, 1].map(pick => ({ ...deal, pick })))

function probe({ deal, effect, limit, credits, pick }: typeof cases[number]) {
  assert.ok(canPair(...pair))
  for (const deck of pair) assert.deepEqual(validate(deck), [])
  const laboratory = effect === 'group' || effect === 'turnEnd'
  const corp = laboratory ? ['echo', hakarl, lab]
    : effect === 'bloop' ? ['echo', 'bloop'] : ['hedge_fund', 'echo', hakarl]
  const runner = laboratory ? [saci, saci, 'hq'] : [saci, saci, 'hq', 'rd']
  let step = -1, before: number | undefined
  const rows = Array.from(trace(pair, { seed, index: deal, mode: 'policy', limit,
    tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, v => {
    step++
    const { actions, side, phase } = v
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions[0].trigger === 'derez') {
      assert.equal(step, limit - 2)
      assert.equal(side, 'runner')
      assert.equal(v.corp.credits, credits)
      assert.deepEqual(actions.map(a => a.id), [saci, saci])
      const [echo, other] = v.servers.flatMap(s => s.ice)
      assert.equal(echo.seenId, 'echo')
      assert.equal(!!echo.rezzed, false)
      assert.deepEqual(actions.map(a => a.card), echo.hosted?.map(p => p.uid))
      // The triggering payment must not tell the Runner which ice is
      // about to rez. Hákarl's optional effect is already public.
      assert.equal(other.id, effect === 'bloop' ? undefined : hakarl)
      assert.equal(!!other.rezzed, effect !== 'bloop')
      before = v.runner.credits
      return pick
    }
    if (step === limit - 1) {
      assert.ok(before !== undefined)
      assert.equal(v.runner.credits, before + 6)
      assert.equal(v.corp.credits, credits)
      assert.equal(side, effect === 'group' ? 'runner' : 'corp')
      assert.equal(v.window, effect === 'group' ? 'initiation' : effect === 'turnEnd' ? 'start-window' : 'approach-ice')
      const [echo, other] = v.servers.flatMap(s => s.ice)
      assert.equal(!!echo.rezzed, false)
      assert.equal(other.id, effect === 'bloop' ? 'bloop' : hakarl)
      assert.equal(!!other.rezzed, effect !== 'turnEnd')
      return find('continue')
    }
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'replace' || (v.focus?.id === hakarl && effect === 'turnEnd'))
        return actions.findIndex(a => a.mode === 'decline')
      // Both Saci select the innermost HQ ice. Resolve Hákarl while
      // Echo still has a pending listener, invalidating that occurrence.
      return 0
    }
    if (side === 'corp') {
      if (!laboratory && find('rez') >= 0) return find('rez')
      if (find('score') >= 0) return find('score')
      if (phase === 'action') {
        const id = corp.shift()
        if (id === 'hedge_fund') return find('play', id)
        if (id) return find('play', id, id === lab ? 'new' : id === 'echo' || laboratory ? 'hq' : 'rd')
        if (find('advance', lab) >= 0) return find('advance', lab)
      }
    } else if (phase === 'action' && (!laboratory || runner[0] === saci || v.corp.scored.some(f => f.id === lab))) {
      const next = runner.shift()
      if (next) return next === saci ? find('play', saci) : find('run', undefined, next)
    }
    return find('credit') >= 0 ? find('credit') : find('continue')
  }))
  if (rows[0]?.type === 'game' && rows[0].listeners) {
    const { matched, fired } = listenerCounts(rows)
    assert.equal(matched['derez:saci'], 2)
    assert.equal(fired['derez:saci'], 2)
    assert.equal(matched['rez:echo'], effect === 'bloop' ? 1 : 2)
    assert.equal(fired['rez:echo'], effect === 'turnEnd' ? 2 : 1)
  }
  return rows
}

export const check = reactionCases(cases, probe)
if (import.meta.main) runCases(check)
