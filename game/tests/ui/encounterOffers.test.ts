import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { board } from '../../ui/table/board.ts'
import { arrangeEncounter, blockedEncounterOffers, damageRisk, distinctBreakEffect, encounterOffers } from '../../ui/table/encounterOffers.ts'
import { rigCard } from '../../engine/visitRig.ts'
import { breakCost, canBreak } from '../../engine/breakPlan.ts'
import { catalogKey, english, msg } from '../../engine/messages.ts'
import type { Action } from '../../types.ts'

const samples = examples('encounterOffers')

test('Equal Savant prices retain the printed ability beside the number actually selected', () => {
  const activation = (per: number, type: string): Action => ({
    key: 'activation-' + type, kind: 'ability', label: 'Identical', card: 'one-copy', id: 'savant',
    terms: { effect: msg('Break {0}', per), cost: msg('{0}₡', 2), detail: msg(catalogKey(type)) },
    breakQuote: { ice: 'rainbow', eligible: [0], boost: 0, price: 2, per, max: 1, fixedBatch: true },
  })
  const single = activation(1, 'sentry'), pair = activation(2, 'code gate')
  const quick = { ...single, key: 'quick', dynamic: 'auto-pump-and-break', breakQuote: undefined }
  assert.equal(english(distinctBreakEffect(quick, [single], 0)!), 'Break all')
  const selection = [0]
  for (const actions of [[pair, single], [single, pair]]) {
    for (const action of actions) {
      assert.ok(canBreak(action.breakQuote!, selection))
      assert.equal(breakCost(action.breakQuote!, selection.length).credits, 2)
      assert.equal(english(distinctBreakEffect(action, actions, selection.length)!),
        action === pair ? 'Break 2 · 1 selected · code gate' : 'Break 1 · 1 selected · sentry')
    }
  }
  assert.equal(distinctBreakEffect(single, [single, { ...pair, card: 'other-copy' }], 1), undefined)
  const sage = ['barrier', 'code gate'].map(type => ({ ...activation(1, type), id: 'sage' }))
  assert.deepEqual(sage.map(a => english(distinctBreakEffect(a, sage, 1)!)),
    ['Break 1 · 1 selected · barrier', 'Break 1 · 1 selected · code gate'])
})

test('Grip costs resolve the installed copy through nested hosts and exclude stored copies', () => {
  const v = samples.view('hosted-full-break-replaces-only/runner')
  const host = v.rig[0]
  const breaker = { ...host, uid: 'breaker', id: 'audrey_v2', hostedState: 'installed' as const }
  const stored = { ...breaker, uid: 'stored', hostedState: 'held' as const }
  const inner = { ...host, uid: 'inner', hostedState: 'installed' as const, hosted: [breaker] }
  const rig = [{ ...host, hosted: [stored, inner] }, { ...breaker, uid: 'duplicate' }]
  const nested = { ...v, rig }
  assert.equal(rigCard(nested, breaker.uid), breaker)
  assert.equal(rigCard(nested, stored.uid), undefined)
  assert.equal(rigCard({ ...v, rig: rig.slice(1) }, breaker.uid), undefined)
  for (const a of v.actions.filter(a => a.id === 'botulus')) assert.equal(rigCard(v, a.card)?.id, a.id)
})

test('A hosted full break replaces only its own printed activation, on the same copy', () => {
  const v = samples.view('hosted-full-break-replaces-only/runner')
  const menu = board(v, v.actions)
  const panel = menu.primary.filter(a => a.id === 'botulus')
  const quick = [...menu.cards.keys()].filter(a => a.dynamic === 'auto-pump-and-break')
  const { full, other } = encounterOffers(panel, quick, () => false, false, 1)
  assert.equal(full.length, 3)
  assert.deepEqual(full.filter(a => a.id === 'botulus').map(a => a.card).sort(), ['aSXvrHd6gNrrk1', 'qXgEQTS1FXLB3L'])
  assert.equal(other.length, 0)
  assert.equal(full.find(a => a.id === 'gauss')?.boostCredits, 2)
  // Another mode and older unpaired offers must survive even if their labels match.
  const alternate = { ...panel.find(a => a.fullBreakActivation)!, fullBreakActivation: undefined }
  assert.deepEqual(encounterOffers([...panel, alternate], quick, () => false, false, 1).other, [alternate])
})

test('The power and trash interfaces keep their positions as a breaker gains strength and runs out of counters', () => {
  const slots = (index: number, disabled?: 'trash' | 'power') => {
    const v = samples.view('the-power-and-trash-interfaces/runner', index)
    const [face] = v.rig
    const [target] = v.servers.flatMap(s => s.ice)
    const modes = v.unavailable![face.uid].filter(o => o.kind === 'break')
    v.actions = modes.filter(o => o.abilityMode !== disabled).map(o => ({
      card: face.uid, kind: 'ability', key: index + '-' + o.abilityMode, label: 'Break 1',
      dynamic: 'auto-pump-and-break', breakMode: o.abilityMode, abilityOrder: o.abilityOrder,
    }))
    v.unavailable = { [face.uid]: modes.filter(o => o.abilityMode === disabled)
      .map(o => ({ ...o, encounterBreak: target.uid })) }
    const entries = arrangeEncounter(v.rig, [...v.actions.map(a => ({ face, a, fullKey: a.key })),
      ...blockedEncounterOffers(v, target)])
    return { keys: entries.map(e => e.key), blocked: entries.map(e => 'blocked' in e.entry) }
  }
  const before = slots(0, 'trash')
  assert.deepEqual(before.blocked, [false, true])
  assert.deepEqual(slots(1), { keys: before.keys, blocked: [false, false] })
  assert.deepEqual(slots(2, 'power'), { keys: before.keys, blocked: [true, false] })
})

test('A damage warning uses printed costs, respects prevention and never forecasts from the other seat', () => {
  const risk = (index: number, n: number, odd = true) => damageRisk(samples.view('damage-warning-uses-printed-costs/risk', index), n, odd)
  assert.equal(risk(0, 1), 'flatline')
  assert.equal(risk(1, 0), undefined)
  assert.equal(risk(2, 1), 'end')
  assert.equal(risk(3, 1, false), undefined)
  assert.equal(risk(4, 1), 'possible')
  assert.equal(damageRisk(samples.view('damage-warning-uses-printed-costs/corp'), 1, true), undefined)
})
