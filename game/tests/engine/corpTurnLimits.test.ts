import assert from 'node:assert/strict'
import test from 'node:test'
import type { Face } from '../../types.ts'
import { fixture as room, start, step } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, label, next, play, put, rez, run, use } from '../rulings/rigCases.ts'

const limits = (card: Face) => card.turnLimits?.map(t => t.used)

test('Front Company tracks the first run and the first Archives run separately, even across a late rez', () => {
  const g = fixture()
  g.active = 'corp'
  const front = rez(g, 'front_company', 'new')
  const tiered = put(g, 'tiered_subscription', 'new')
  const root = (uid: string) => g.project('runner').servers.flatMap(s => s.root).find(c => c.uid === uid)!
  g.active = 'runner'
  assert.deepEqual(limits(root(front.uid)), [false, false])
  play(g.makeRun('hq'))
  assert.deepEqual(limits(root(front.uid)), [true, false])
  assert.equal(root(tiered.uid).turnLimits, undefined)
  play(g.rez(tiered, Infinity))
  assert.deepEqual(limits(root(tiered.uid)), [true])
  add(g, 'sure_gamble')
  add(g, 'sure_gamble')
  play(g.makeRun('archives'))
  assert.deepEqual(limits(root(front.uid)), [true, true])
  assert.equal(g.runner.hand.length, 0)
})

test('Sacrifice Zone declines preserve the damage ability, and both limits leave on scoring', () => {
  const g = room(true)
  const zone = put(g, 'sacrifice_zone_expansion', 'new')
  const status = () => limits(g.project('spectator').servers.find(s => s.id === zone.server)!.root[0])
  start(g)
  step(g, 'advance', zone)
  assert.deepEqual(status(), [true, false])
  g.active = 'runner'
  g.serial++
  run(g)
  play(g.emit('success'), d => label(d, /^No$/))
  assert.deepEqual(status(), [false, false])
  play(g.emit('success'))
  assert.deepEqual(status(), [false, true])
  assert.equal(zone.counters.advancement, 0)
  g.move(zone, 'scored')
  assert.equal(g.project('spectator').corp.scored[0].turnLimits, undefined)
})

test('A scored agenda shows its last use without refreshing an empty ability next turn', () => {
  const g = fixture(), sermon = add(g, 'flower_sermon')
  g.move(sermon, 'scored')
  sermon.counters.agenda = 1
  const status = () => limits(g.project('runner').corp.scored[0])
  assert.deepEqual(status(), [false])
  use(g, sermon)
  assert.equal(sermon.counters.agenda, 0)
  assert.deepEqual(status(), [true])
  g.serial++
  assert.equal(status(), undefined)
})

function directAccess(g: ReturnType<typeof fixture>, server = 'hq') {
  play(g.play(add(g, 'direct_access')), d => {
    if (d.options[0].pickPurpose === 'run') return d.options.findIndex(o => o.mode === server)
    const i = d.options.findIndex(o => o.kind === 'rez' || o.kind === 'dynamic-ability')
    return i < 0 ? next(d) : i
  })
}

test('Direct Access closes Sable’s first marked run window but leaves Zahya’s optional ability unused', () => {
  for (const [id, perUse] of [
    ['nyusha_sable_sintashta_symphonic_prodigy', false],
    ['zahya_sadeghi_versatile_smuggler', true],
  ] as const) {
    const g = fixture(undefined, id)
    add(g, 'hedge_fund')
    g.flags['mark:hq'] = 1
    directAccess(g)
    const spent = () => limits(g.project('corp').runner.identity)
    assert.deepEqual(spent(), [!perUse])
    const { clicks, credits } = g.runner
    play(g.makeRun('hq'))
    assert.equal(g.runner.clicks, clicks)
    assert.equal(g.runner.credits, credits + Number(perUse))
    assert.deepEqual(spent(), [true])
  }
})

test('Direct Access counts Grubber’s bad publicity and the success after its subroutines for both identities', () => {
  const g = fixture('editorial_division_ad_nihilum', 'ryo_phoenix_ono_out_of_the_ashes')
  put(g, 'grubber', 'hq')
  const card = add(g, 'hedge_fund')
  directAccess(g)
  assert.equal(g.corp.badPub, 1)
  assert.deepEqual(limits(g.project('runner').corp.identity), [true])
  assert.deepEqual(limits(g.project('corp').runner.identity), [true])
  play(g.badPublicity(1), d => assert.fail(d.prompt))
  play(g.makeRun('hq'))
  assert.equal(card.zone, 'hand')
})

test('Masterwork and Tatu-Bola installs during Direct Access count for Az and A Teia', () => {
  const g = fixture('a_teia_ip_recovery', 'az_mccaffrey_mechanical_prodigy')
  const site = rez(g, 'tatu_bola', 'new').server!
  put(g, 'mayfly')
  put(g, 'masterwork_v37')
  g.serial++
  g.flags = {}
  const docklands = add(g, 'docklands_pass'), tithe = add(g, 'tithe')
  directAccess(g, site)
  assert.equal(docklands.zone, 'installed')
  assert.equal(tithe.server, site)
  assert.deepEqual(limits(g.project('corp').runner.identity), [true])
  assert.deepEqual(limits(g.project('runner').corp.identity), [true])
  const before = g.runner.credits, hardware = add(g, 'buffer_drive')
  play(g.install(hardware))
  assert.equal(before - g.runner.credits, hardware.card.cost)
  put(g, 'nico_campaign', site, d => assert.fail(d.prompt))
})
