import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { board } from '../../ui/table/board.ts'
import { arrangeEncounter, blockedEncounterOffers, damageRisk, encounterOffers } from '../../ui/table/encounterOffers.ts'

const samples = examples('encounterOffers')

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
