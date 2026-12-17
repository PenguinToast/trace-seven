import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './ob_window_probe.ts'

type Step = Extract<ReturnType<typeof probe>[number], { type: 'step' }>
type Piece = { id?: string, strength?: number, rezzed?: boolean, counters?: { power?: number } }
const prototype = 'working_prototype', yakov = 'yakov_erikovich_avdakov', plaza = 'public_access_plaza'
const excavator = 'svyatogor_excavator', barry = 'barry_baz_wong_tri_maf_veteran'
const focus = (r: Step) => r.view.focus && 'id' in r.view.focus ? r.view.focus.id : undefined
const roots = (r: Step): Piece[] => r.state.servers.flatMap(s => s.root)
const power = (r: Step) => roots(r).find(p => p.id === prototype)?.counters?.power

function sample(plan: Partial<Parameters<typeof probe>[0]>) {
  const rows = probe({ plazaFirst: false, ...plan }).filter(r => r.type === 'step')
  const orders = rows.filter(r => r.actions[0].pickPurpose === 'order')
  const install = rows.find(r => focus(r) === barry)
  const last = rows.at(-1)!
  assert.deepEqual([last.phase, last.side, last.state.corp.clicks], ['action', 'corp', 3])
  return { orders, install, last, rows }
}

test('Stavka and Prototype resolve before Barry and the suspended Excavator payment', () => {
  for (const prototypeFirst of [false, true]) for (const accept of [false, true]) {
    const { orders, install, last, rows } = sample({ prototypeFirst, install: accept })
    assert.deepEqual(orders.map(r => r.actions[0].trigger), ['turnStart', 'trash', 'rez'])
    assert.deepEqual(orders.map(r => r.actions.map(a => a.card)), [
      ['remote3.root.0', 'remote4.root.0'], ['corp.identity', 'remote1.root.0'], ['hq.ice.0', 'remote2.root.0'],
    ])
    const trash = rows.find(r => focus(r) === 'stavka' && r.actions[0].pickPurpose === 'trash')!
    assert.equal(power(trash), prototypeFirst ? 4 : 3)
    assert.equal(power(install!), 4)
    assert.equal(install!.state.corp.credits, 0)
    assert.deepEqual(install!.actions.map(a => a.id ?? a.mode), ['the_twinning', 'decline'])
    assert.equal(last.state.rig.length, Number(accept))
    assert.equal(last.state.corp.credits, 6)
  }
})

test('Trashing a pending sibling cancels that copy while the resolving Excavator still pays', () => {
  for (const target of [prototype, excavator, plaza]) {
    const { last, install } = sample({ target })
    assert.equal(last.state.corp.discard.at(-1), target)
    assert.equal(power(install!), target === prototype ? undefined : 4)
    assert.equal(last.state.corp.credits, target === plaza ? 5 : 6)
    // The turn-start trash occurs outside a run. No strength bonus persists.
    const ice: Piece[] = last.state.servers.find(s => s.id === 'hq')!.ice
    assert.deepEqual(ice.map(p => [p.id, p.rezzed, p.strength]), [['stavka', true, 2]])
  }
  assert.equal(sample({ target: plaza, plazaFirst: true }).last.state.corp.credits, 6)
})

test('Yákov earns its own trash reward and can lose its pending Hostile Architecture reward', () => {
  for (const yakovFirst of [false, true]) {
    const { install, last } = sample({ target: yakov, yakovFirst })
    assert.equal(install!.state.corp.credits, yakovFirst ? 4 : 2)
    assert.equal(last.state.corp.credits, yakovFirst ? 8 : 6)
  }
})

test('Declining a search leaves R&D intact while choosing no card still shuffles it', () => {
  for (const stop of ['excavator', 'search', 'pick'] as const) {
    const { rows, last, install, orders } = sample({ stop })
    assert.equal(install, undefined)
    assert.equal(orders.length, stop === 'excavator' ? 1 : 2)
    assert.equal(last.state.corp.credits, stop === 'excavator' ? 1 : 6)
    assert.equal(rows.slice(orders[0].step).some(r => r.chance.length > 0), stop === 'pick')
  }
})
