import assert from 'node:assert/strict'
import test from 'node:test'
import { iceStrength } from '../../ai/encounters.ts'
import { context } from '../../ai/context.ts'
import { historicalAccess } from '../../ai/runEconomy.ts'
import { opening, setup } from '../../ai/runner/setup.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Stim Graft pays for a winning steal before the otherwise lethal run-end hit', () => {
  const g = fixture()
  put(g, 'reboot_stim_graft')
  put(g, 'corroder')
  const wall = rez(g, 'ice_wall', 'new')
  const prize = put(g, 'priority_requisition', wall.server)
  prize.faceup = true
  g.runner.credits = 0
  g.runner.clicks = 1
  const x = context(g.project('runner'), 'hard', {}, {})
  assert.ok(run(x, x.server(wall.server!)!, 'reboot_stim_graft').score < 0)
  g.runner.extraPoints = g.goal - 3
  g.check()
  assert.throws(() => play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {})),
    () => g.winner === 'runner')
  assert.ok(g.runner.scored.includes(prize))
})

test('Cartographer forecasts the changing net payout of a three-click activation', () => {
  for (const power of [4, 2]) {
    const g = fixture()
    const resource = put(g, 'reboot_cartographer')
    resource.counters.power = power
    g.runner.credits = 0
    g.runner.clicks = 3
    const pilot = hardPilot(g, 'runner', {})
    let quoted = false
    play(g['actionPhase']('runner', g.runner), d => {
      const v = decisionView(g, d)
      if (v.actions.some(a => a.kind === 'ability' && a.card === resource.uid)) {
        const x = context(v, 'hard', {}, {})
        const predicted = setup(x).find(m => m.label === resource.id)!.step(opening(x))!
        assert.equal(predicted.clicks, 0)
        assert.equal(predicted.credits, 6 - power)
        assert.equal(predicted.grip, power)
        quoted = true
      }
      return pilot(d)
    })
    assert.ok(quoted)
    assert.equal(g.runner.hand.length, power)
    assert.equal(g.runner.credits, 6 - power)
  }
})

test('Sonia installs Hype from the heap, counting the access from its actual reverse', () => {
  const g = fixture(undefined, 'reboot_sonia_nahar_steadfast_salvager')
  const copy = add(g, 'reboot_hype', 'discard')
  g.runner.clicks = 1
  play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
  assert.equal(copy.id, 'reboot_hope')
  const v = g.project('runner')
  assert.equal(historicalAccess(v, v.servers.find(s => s.id === 'rd')!, '', false), 1)
})

test('The Horde waits for a card before taking the third central success', () => {
  const g = fixture(undefined, 'reboot_the_horde_defiant_disenfrancistos')
  g.runner.identity.counters.power = 2
  const rd = () => {
    const x = context(g.project('runner'), 'hard', {}, {})
    return run(x, x.server('rd')!).score
  }
  assert.ok(rd() < 0)
  add(g, 'sure_gamble')
  assert.ok(rd() > 0)
})

test('A short grip rejects unsafe self-damage and a negative hand limit', () => {
  for (const id of ['reboot_lab_rat', 'reboot_gyrodrive_soles', 'reboot_synaptic_remodulator', 'reboot_brain_cage']) {
    const g = fixture()
    const tool = add(g, id)
    g.runner.core = 1
    g.runner.clicks = 1
    play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
    assert.equal(tool.zone, 'hand', id)
  }
})

test('Savoir-faire reserves enough to install a matching breaker and use it during the encounter', () => {
  for (const id of ['savoir_faire', 'reboot_savoir_faire']) {
    const g = fixture()
    put(g, id)
    add(g, 'mimic')
    const fracter = add(g, 'corroder')
    rez(g, 'ice_wall', 'rd')
    g.runner.credits = 4
    g.runner.clicks = 0
    play(g.makeRun('rd'), hardPilot(g, 'runner', {}))
    const cheaper = id === 'reboot_savoir_faire'
    assert.equal(!!g.flags['success:rd'], cheaper)
    assert.equal(fracter.zone, cheaper ? 'installed' : 'hand')
  }
})

test('Archives Interface removes multiple hazards while preserving agendas for the breach', () => {
  const g = fixture()
  put(g, 'reboot_archives_interface')
  const traps = Array.from({ length: 3 }, () => add(g, 'shock', 'discard'))
  const agenda = add(g, 'project_beale', 'discard')
  for (const f of [agenda, ...traps]) f.faceup = true
  play(g.makeRun('archives'), hardPilot(g, 'runner', {}))
  assert.ok(g.runner.scored.includes(agenda))
  assert.ok(traps.every(t => g.corp.other.includes(t)))
})

test('Both prints of The Personal Touch take the fixed breaker across the live strength threshold', () => {
  for (const id of ['the_personal_touch', 'reboot_the_personal_touch']) {
    const g = fixture()
    put(g, 'corroder')
    const killer = put(g, 'mimic')
    const ice = rez(g, 'hunter', 'hq')
    const tool = put(g, id, undefined, hardPilot(g, 'runner', {}))
    assert.equal(tool.host, killer)
    assert.equal(g.strength(killer), g.strength(ice))
  }
})

test('Hades Shard takes the free install on an empty pile but preserves a known steal', () => {
  for (const known of [true, false]) {
    const g = fixture(), shard = add(g, 'hades_shard')
    if (known) add(g, 'project_beale', 'discard').faceup = true
    play(g.makeRun('archives'), hardPilot(g, 'runner', {}))
    assert.equal(shard.zone, known ? 'hand' : 'installed')
    assert.equal(g.runner.points, known ? 2 : 0)
  }
})

test('Data Dealer converts a Fan Site while keeping the agenda worth points', () => {
  const g = fixture()
  put(g, 'data_dealer')
  const agenda = add(g, 'project_beale')
  g.addToScore(agenda, 'runner', 0)
  g.addToScore(put(g, 'fan_site'), 'runner', 0)
  g.check()
  const points = g.runner.points
  g.runner.credits = 0
  g.runner.clicks = 1
  play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
  assert.equal(g.runner.credits, 9)
  assert.equal(g.runner.points, points)
  assert.deepEqual(g.runner.scored, [agenda])
})

test('A heap install covers the ice revealed on the way to a central', () => {
  const g = fixture()
  put(g, 'reboot_clone_chip')
  add(g, 'mimic', 'discard')
  const breaker = add(g, 'corroder', 'discard')
  rez(g, 'ice_wall', 'rd')
  g.runner.credits = 3
  play(g.makeRun('rd'), hardPilot(g, 'runner', {}))
  assert.equal(breaker.zone, 'installed')
  assert.equal(g.flags['success:rd'], 1)
})

test('Ice Carver weakens the next encounter, not protected ice or a second time during the encounter', () => {
  const g = fixture()
  put(g, 'ice_carver')
  put(g, 'mimic')
  const sentry = rez(g, 'hunter', 'rd')
  const protectedIce = rez(g, 'lotus_field', 'hq')
  const x = context(g.project('runner'), 'hard', {}, {})
  assert.equal(iceStrength(x.v, x.face(sentry.uid)!), 3)
  assert.equal(iceStrength(x.v, x.face(protectedIce.uid)!), g.strength(protectedIce))
  const pilot = hardPilot(g, 'runner', {})
  let checked = false
  play(g.makeRun('rd'), d => {
    const v = decisionView(g, d)
    if (d.side === 'runner' && v.run?.phase === 'encounter-ice') {
      const x = context(v, 'hard', {}, {})
      assert.equal(iceStrength(v, x.face(sentry.uid)!), 3)
      checked = true
    }
    return pilot(d)
  })
  assert.ok(checked)
})

test('Extra hand capacity makes a temporary hand-limit penalty affordable for income', () => {
  const g = fixture()
  add(g, 'easy_mark')
  put(g, 'reboot_brain_cage')
  assert.equal(g.runner.core, 1)
  for (let i = 0; i < 3; i++) add(g, 'femme_fatale')
  const income = add(g, 'reboot_lab_rat')
  g.runner.clicks = 1
  g.runner.credits = 3
  play(g['actionPhase']('runner', g.runner), hardPilot(g, 'runner', {}))
  assert.equal(income.zone, 'installed')
  assert.equal(g.project('runner').runner.handSize, 3)
})
