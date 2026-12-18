/**
 * A three-point Urtica access and a two-point Reaper Function turn start,
 * plus two consecutive Sting accesses with The Prāna Condenser and Airblade.
 * node --experimental-strip-types bench/rust/prevention_probe.ts [--case N] [--verify EXE]
 */
import assert from 'node:assert/strict'
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const prana = 'prana_condenser', blade = 'airbladex_jsrf_ed', ambush = 'urtica_cipher', reaper = 'reaper_function'
const pair: [Deck, Deck] = [
  { name: 'Condenser', identity: 'jinteki_restoring_humanity', side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    [ambush]: 3, [prana]: 3, [reaper]: 3, boto: 3, anemone: 3, storgotic_resonator: 3,
    hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } },
  { name: 'Airblade', identity: 'zahya_sadeghi_versatile_smuggler', side: 'runner', format: 'open', cards: {
    [blade]: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, the_twinning: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
  } },
]


type Plan = { source: string; initial?: number; prevent?: boolean; again?: number }
export const plans: Plan[] = []
// The active Runner can pay again only if the Corp prevented damage and
// left some incoming. The Condenser has only one use per occurrence.
for (const initial of [0, 1, 2]) {
  plans.push({ source: ambush, initial, prevent: false })
  for (let again = 0; again <= 2 - initial; again++) {
    plans.push({ source: ambush, initial, prevent: true, again: initial === 2 ? undefined : again })
  }
}
plans.push({ source: ambush, initial: 3 }, { source: reaper, prevent: false }, { source: reaper, prevent: true })
plans.push({ source: 'cataloguer' })

// Two consecutive Stings. The first is accessed on a run, the next
// through Cataloguer's click ability. Only the first allows Airblade.
function outsideRun() {
  const replace = (deck: Deck, from: string, to: string) => ({ ...deck,
    cards: Object.fromEntries(Object.entries(deck.cards).map(([k, n]) => [k === from ? to : k, n])) })
  const corp = replace(pair[0], 'superconducting_hub', 'sting')
  const runner = replace(pair[1], 'the_twinning', 'cataloguer')
  assert.ok(canPair(corp, runner) && !validate(corp).length && !validate(runner).length)
  const spec = { seed: 'e102-priority', index: 1297, mode: 'policy' as const, limit: 48, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true }
  const offers: string[] = []
  const rows = Array.from(trace([corp, runner], spec, ({ actions, side, phase, focus, runner }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (find('rez', prana) >= 0) return find('rez', prana)
    if (phase === 'action' && side === 'corp' && find('play', prana, 'new') >= 0) return find('play', prana, 'new')
    if (phase === 'action' && side === 'runner') {
      if (runner.clicks === 4) return find('play', blade)
      if (runner.clicks === 3) return find('play', 'cataloguer')
      if (runner.clicks === 2) return find('run', undefined, 'rd')
      return find('ability', 'cataloguer')
    }
    if (phase === 'choice') {
      if (focus?.id === blade || focus?.id === prana) {
        offers.push(focus.id)
        return actions.findIndex(a => focus.id === blade ? a.mode === 1 : a.answer === true)
      }
      return actions.findIndex(a => a.answer === false || a.mode === 'decline')
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'steal')
    for (const kind of ['keep', 'continue', 'credit', 'pass', 'end-turn']) {
      const i = find(kind)
      if (i >= 0) return i
    }
    throw Error('Unexpected Cataloguer setup')
  }))
  assert.deepEqual(offers, [blade, prana])
  const last = rows.at(-2)
  assert.ok(last?.type === 'step' && last.phase === 'response')
  assert.deepEqual(last.state.runner.scored, ['sting', 'sting'])
  assert.equal(last.state.runner.discard.length, 0)
  return rows
}

export function probe(plan: Plan) {
  if (plan.source === 'cataloguer') return outsideRun()
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid prevention registration')
  const onRun = plan.source === ambush
  // Include the next normal priority prompt after leaving the accessed card,
  // or the first Corp action after Reaper and the mandatory draw.
  const limit = onRun ? 37 + Number(plan.prevent !== undefined) + Number(plan.again !== undefined) : 46
  const spec = { seed: 'prevent', index: 85, mode: 'policy' as const, limit, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true }
  const offers: string[] = []
  const steps = Array.from(trace(pair, spec, ({ actions, side, phase, focus, corp, runner }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (phase === 'choice') {
      if (focus?.id === reaper) return actions.findIndex(a => a.answer === true)
      if (focus?.id === blade) {
        const n = offers.length ? plan.again : plan.initial
        const max = offers.length ? 2 - (plan.initial ?? 0) : 3
        assert.equal(side, 'runner')
        assert.deepEqual(actions.map(a => a.mode), Array.from({ length: max + 1 }, (_, i) => i))
        assert.ok(actions.every(a => a.pickPurpose === 'preventDamage'))
        offers.push(blade)
        return actions.findIndex(a => a.mode === n)
      }
      if (focus?.id === prana) {
        assert.equal(side, 'corp')
        assert.deepEqual(actions.map(a => a.answer), [true, false])
        offers.push(prana)
        return actions.findIndex(a => a.answer === plan.prevent)
      }
      throw Error('Unexpected prevention choice')
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'leave')
    if (find('rez', prana) >= 0) return find('rez', prana)
    if (!onRun && find('rez', reaper) >= 0) return find('rez', reaper)
    if (phase === 'action' && side === 'corp' && !offers.length) {
      if (corp.clicks === 3) return find('play', prana, 'new')
      if (corp.clicks === 2) return find('play', plan.source, 'new')
      if (onRun && corp.clicks === 1) return find('advance', ambush)
    }
    if (phase === 'action' && side === 'runner') {
      if (runner.clicks === 4) return find('play', blade)
      if (onRun && runner.clicks === 3) return find('run', undefined, 'remote2')
    }
    for (const kind of ['keep', 'continue', 'credit', 'pass', 'end-turn']) {
      const i = find(kind)
      if (i >= 0) return i
    }
    throw Error('Unexpected prevention setup')
  }))
  assert.deepEqual(offers, [
    ...(onRun ? [blade] : []), ...(plan.prevent !== undefined ? [prana] : []),
    ...(plan.again !== undefined ? [blade] : []),
  ])
  const last = steps.at(-2)
  assert.ok(last?.type === 'step')
  assert.deepEqual([last.phase, last.side], onRun ? ['response', 'runner'] : ['action', 'corp'])
  const paid = (plan.initial ?? 0) + (plan.again ?? 0), gained = Number(!!plan.prevent)
  const { corp, runner, servers, rig } = last.state
  assert.equal(corp.credits, (onRun ? 3 : 2) + 3 * gained)
  const power = (p?: { counters?: { power?: number } }) => p?.counters?.power ?? 0
  assert.equal(power(servers.find(s => s.id === 'remote1')!.root[0]), gained)
  assert.equal(power(rig[0]), 3 - paid)
  assert.equal(runner.discard.includes(blade), paid === 3)
  assert.equal(runner.discard.filter(id => id !== blade).length, (onRun ? 3 : 2) - paid - gained)
  return steps
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
