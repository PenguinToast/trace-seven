import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './breach_probe.ts'

type Plan = Parameters<typeof probe>[0]
type Step = Extract<ReturnType<typeof probe>[number], { type: 'step' }>
type Piece = { id?: string, counters?: { credit?: number, power?: number }, hosted?: Piece[] }
const cup = 'cupellation', twin = 'the_twinning', drone = 'devadatta_drone'
const grid = 'shackleton_grid', reality = 'nbn_reality_plus'
const cards = (step: Step) => step.actions.map(a => a.card)
const rig = (step: Step): Piece[] => step.state.rig
const focus = (step: Step) => step.view.focus && 'id' in step.view.focus ? step.view.focus.id : undefined

function sample(plan: Plan) {
  const tape = probe(plan)
  const end = tape.at(-1)!
  assert.ok(end.type === 'end')
  const rows = tape.filter(r => r.type === 'step')
  const last = rows.at(-1)!
  const access = rows.filter(r => r.phase === 'access')
  const order = rows.filter(r => r.actions[0].trigger === 'breach')
  const prompts = (id: string) => rows.filter(r =>
    r.phase === 'choice' && r.view.run?.phase === 'breach' && focus(r) === id)
  return { rows, last, end, access, order, prompts }
}

test('Threat from HQ lets Eru add an access on the redirected Archives run in every order', () => {
  for (const order of [0, 1, 2] as const) {
    const branch = sample({ name: 'threat', order })
    const [first] = branch.order
    assert.equal(first.view.run?.server, 'archives')
    assert.deepEqual(cards(first), ['runner.identity', 'rig.0', 'rig.1'])
    assert.equal(first.choice, order)
    assert.deepEqual(branch.access.map(r => r.view.accessing?.from), ['hq', 'rd', 'rd', 'rd'])
    assert.equal(branch.prompts('wake_implant_v2a_jrj').length, 1)
    assert.equal(rig(branch.last)[1].counters?.power ?? 0, 0)
  }
})

test('Beatriz grants one extra access before the redirected R&D breach order', () => {
  for (const order of [0, 1] as const) {
    const { order: [choose], access } = sample({ name: 'redirect', order, skip: order === 1 })
    assert.equal(choose.view.run?.server, 'hq')
    assert.deepEqual(cards(choose), ['runner.identity', 'rig.1'])
    assert.equal(access.length, order ? 2 : 4)
    assert.ok(access.every(r => r.view.accessing?.from === 'rd'))
  }
})

test('Each Drone spends from the chosen copy before Pretty Mary checks the access count', () => {
  for (const order of [1, 2] as const) {
    const branch = sample({ name: 'drones', order, spend: 1 })
    assert.deepEqual(cards(branch.order[0]), ['runner.identity', 'rig.0', 'rig.1'])
    assert.deepEqual(cards(branch.order[1]), ['runner.identity', order === 1 ? 'rig.1' : 'rig.0'])
    assert.deepEqual(rig(branch.last).slice(0, 2).map(p => p.counters?.power), order === 1 ? [1, 2] : [2, 1])
    assert.equal(branch.access.length, 3)
  }
  const all = sample({ name: 'drones', order: 0, spend: 2 })
  assert.equal(all.prompts('pretty_mary_da_silva')[0].step, all.prompts(drone)[1].step + 1)
  assert.equal(all.access.length, 5)
  const none = sample({ name: 'drones', order: 0, spend: 0 })
  assert.equal(none.prompts('pretty_mary_da_silva').length, 0)
  assert.equal(none.access.length, 1)
})

test('Empty listeners still match and can become payable after Cupellation leaves the rig', () => {
  const paid = sample({ name: 'cups', order: cup })
  assert.deepEqual(paid.order.map(cards), [
    ['runner.identity', 'rig.0'], ['runner.identity', 'rig.0', 'rig.2'], ['runner.identity', 'rig.1'],
  ])
  assert.equal(paid.prompts(cup).length, 1)
  assert.equal(paid.prompts(twin).length, 1)
  assert.deepEqual(rig(paid.last).map(p => p.id), ['cezve', twin])
  assert.deepEqual(paid.access.map(r => r.view.accessing?.total), [1, 4, 4, 4, 4])
  const early = sample({ name: 'cups', order: twin })
  assert.equal(early.prompts(twin).length, 0)
  assert.equal(rig(early.last)[1].counters?.power, 1)
  assert.equal(early.access.at(-1)!.view.accessing?.total, 3)
  const pool = sample({ name: 'cups', order: cup, pool: true })
  assert.equal(pool.prompts(twin).length, 0)
  assert.equal(rig(pool.last)[0].counters?.credit, 2)
  assert.equal(pool.last.state.runner.credits, paid.last.state.runner.credits - 1)
})

test('Rotary waits for Sebastião, both Ásmund selections and Reality Plus before the remaining Drone', () => {
  const nested = sample({ name: 'rotary', order: 0 })
  const offer = nested.prompts('sebastiao_souza_pessoa_activist_organizer')[0]
  const corp = nested.prompts(reality)[0]
  assert.equal(offer.step + 3, corp.step)
  assert.equal(corp.side, 'corp')
  assert.deepEqual(rig(corp)[2].hosted?.map(p => p.id), ['audrey_v2', 'banner'])
  assert.equal(corp.step + 1, nested.prompts(drone)[0].step)
  assert.equal(nested.access.length, 3)
  assert.equal(nested.last.state.runner.tags, 1)
  const droneFirst = sample({ name: 'rotary', order: 1 })
  assert.deepEqual(droneFirst.last.state.rig, nested.last.state.rig)
  const draw = sample({ name: 'rotary', order: 0, draw: true })
  assert.equal(draw.last.state.corp.hand.length, nested.last.state.corp.hand.length + 2)
  assert.equal(draw.access[0].view.accessing?.id, nested.access[2].view.accessing?.id)
})

test('Declining a tag, the install or the search only skips the appropriate child', () => {
  const tag = sample({ name: 'rotary', order: 0, decline: 'tag' })
  assert.equal(tag.prompts(reality).length, 0)
  assert.equal(tag.access.length, 2)
  for (const decline of ['install', 'search'] as const) {
    const branch = sample({ name: 'rotary', order: 0, decline })
    assert.equal(branch.prompts(reality).length, 1)
    assert.equal(rig(branch.last).length, decline === 'install' ? 2 : 3)
    assert.equal(rig(branch.last).at(-1)?.hosted, undefined)
    assert.equal(branch.access.length, 3)
  }
})

test('A connection installed by the tag only matches the following breach', () => {
  for (const order of [0, 1] as const) {
    const branch = sample({ name: 'late', order })
    assert.deepEqual(cards(branch.order[0]), ['rig.0', 'rig.1'])
    assert.deepEqual(cards(branch.order[1]), ['rig.0', 'rig.1', 'rig.2'])
    assert.equal(branch.order[1].actions[2].id, 'manuel_lattes_de_moura')
    assert.deepEqual(branch.access.map(r => r.view.accessing?.index), [1, 2, 3, 1, 2, 3])
  }
})

test('Shackleton damage resolves after paying Cezve but before trashing Cupellation', () => {
  for (const damage of [false, true]) {
    const branch = sample({ name: 'grid', damage })
    const hit = branch.prompts(grid)[0]
    assert.deepEqual(rig(hit).map(p => p.id), [cup, 'cezve', twin])
    assert.equal(rig(hit)[1].counters?.credit, 1)
    assert.equal(rig(hit)[2].counters?.power, 1)
    assert.equal(hit.state.runner.hand.length, 4)
    assert.equal(branch.last.state.runner.hand.length, damage ? 0 : 4)
    assert.equal(branch.last.state.runner.discard.at(-1), cup)
    assert.equal(branch.last.phase, 'response')
    assert.equal(branch.access.at(-1)!.view.accessing?.total, 5)
  }
})

test('Touchstone spending orders both Runner rewards, then the Corp offer, before resuming breach', () => {
  for (const payment of [0, 1] as const) for (const undefended of [false, true]) {
    const branch = sample({ name: 'back', damage: false, payment, undefended })
    const paid = branch.rows.find(r => r.actions[0].trigger === 'usedHardware')!
    assert.deepEqual(paid.actions.map(a => [a.card, a.trigger]), [['rig.1', 'usedHardware'], ['rig.3', 'spendInstalled']])
    assert.equal(rig(paid)[2].counters?.credit, 0)
    const resume = branch.order.at(-1)!
    assert.equal(resume.step - paid.step, undefended ? 1 : 2)
    assert.deepEqual(cards(resume), ['runner.identity', 'rig.2'])
    assert.deepEqual(rig(resume).map(p => p.counters?.power), [1, undefined, 1])
    assert.equal(rig(branch.last)[2].counters?.power, 0)
  }
  const lethal = sample({ name: 'back', payment: 1, damage: true })
  assert.equal(lethal.end.winCondition, 'flatline')
  assert.equal(lethal.end.winner, 'corp')
  const pieces: Piece[] = lethal.end.state.rig
  assert.equal(pieces[0].id, cup)
  assert.equal(pieces[0].hosted?.[0].id, 'csr_campaign')
  assert.equal(pieces[3].counters?.power, 1)
  assert.equal(focus(lethal.last), grid)
})
