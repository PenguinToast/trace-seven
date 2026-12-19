import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, board, exercise, install, live, pass, pick, scored, use } from '../rulings/legacyBoardHelpers.ts'
import { resolveTrace } from '../../engine/cards/shared/events.ts'

for (const [id, counters] of Object.entries({
  project_wotan: 3,
  geothermal_fracking: 2,
  firmware_updates: 3,
  high_risk_investment: 1,
  house_of_knives: 3,
  voting_machine_initiative: 3,
  sensor_net_activation: 1,
  armored_servers: 1,
  timely_public_release: 1,
})) {
  test(id + ' loads spendable agenda counters only when scored', () => {
    const g = board()
    const p = agenda(g, id)
    exercise(g.score(p))
    assert.equal(p.counters.agenda, counters)
    const q = add(g, id, 'deck')
    exercise(g.makeRun('rd'), pass)
    assert.ok(g.runner.scored.includes(q))
    assert.equal(q.counters.agenda || 0, 0)
  })
}

test('Character Assassination gives Fall Guy no opportunity to prevent the trash', () => {
  const g = board()
  const guard = install(g, 'fall_guy')
  const resource = install(g, 'kati_jones')
  exercise(g.score(agenda(g, 'character_assassination')), d => pick(d, resource))
  assert.ok(g.runner.discard.includes(resource))
  assert.equal(guard.zone, 'installed')
})

test('Sacrificial Construct can prevent SDS Drone Deployment on score, but cannot prevent its steal cost', () => {
  const g = board()
  const guard = install(g, 'sacrificial_construct')
  const target = install(g, 'corroder')
  exercise(g.score(agenda(g, 'sds_drone_deployment')), d => pick(d, target))
  assert.equal(target.zone, 'installed')
  assert.ok(g.runner.discard.includes(guard))

  const second = install(g, 'sacrificial_construct')
  const prize = add(g, 'sds_drone_deployment', 'deck')
  exercise(g.makeRun('rd'), d => d.phase === 'access' ? pick(d, /Steal/, target) : pick(d, target, /Pass priority/))
  assert.ok(g.runner.scored.includes(prize))
  assert.ok(g.runner.discard.includes(target))
  assert.equal(second.zone, 'installed')
})

test('A tag from MCA Informant discounts Freedom of Information and earns income with Escalate Vitriol', () => {
  const g = board()
  const p = install(g, 'freedom_of_information', 'new')
  const base = g.advancement(p)
  install(g, 'kati_jones')
  exercise(g.play(add(g, 'mca_informant')))
  g.runner.tags = 1
  assert.equal(g.advancement(p), base - 2)
  const income = scored(g, 'escalate_vitriol')
  const before = g.corp.credits
  use(g, income)
  assert.equal(g.corp.credits, before + 2)
})

test('Each Net Quarantine pays for complete pairs of credits bid on every trace', () => {
  const g = board()
  scored(g, 'net_quarantine')
  scored(g, 'net_quarantine')
  const trace = add(g, 'sea_source')
  for (const bid of [3, 4]) {
    const before = g.corp.credits
    exercise(resolveTrace({ print: trace.id }, 1)(g, trace), d => d.traceBid && d.side === 'runner' ? bid : 0)
    assert.equal(g.corp.credits, before + 2 * Math.floor(bid / 2))
  }
})

test('A search for any card must take one if R&D is nonempty, even when spending a dividend is optional', () => {
  for (const id of ['the_future_is_now', 'off_the_books']) {
    const g = board()
    g.active = 'corp'
    const p = agenda(g, id)
    p.counters.advancement++
    const chosen = g.corp.deck[0]
    let searched = false
    const answer = (d: Parameters<typeof pass>[0]) => {
      if (!d.options.some(o => o.card === chosen.uid)) return pick(d, 'Yes')
      searched = true
      assert.ok(d.options.every(o => o.card), 'Unrestricted search cannot fail to find')
      return pick(d, chosen)
    }
    exercise(g.score(p), answer)
    if (id === 'off_the_books') exercise(g.emit('turnEnd'), answer)
    assert.ok(searched)
    assert.ok(g.corp.hand.includes(chosen))
    assert.equal(p.counters.agenda || 0, 0)
  }
})

test('Azef cannot score by trashing a rezzed Architect but can trash an unrezzed copy', () => {
  const g = board(), p = agenda(g, 'azef_protocol')
  const safe = live(g, 'architect', 'rd')
  assert.ok(!g.canScore(p))
  const cost = install(g, 'architect', 'hq')
  add(g, 'sure_gamble')
  add(g, 'diesel')
  assert.ok(g.canScore(p))
  exercise(g.score(p), d => {
    assert.ok(!d.options.some(o => o.card === safe.uid))
    return pick(d, cost)
  })
  assert.equal(safe.zone, 'installed')
  assert.equal(cost.zone, 'discard')
  assert.ok(g.corp.scored.includes(p))
  assert.equal(g.runner.hand.length, 0)
})

test('No follow-up from Kimberlite or Standoff can be bought by trashing protected ice', () => {
  for (const id of ['kimberlite_field', 'standoff']) {
    const g = board(), p = agenda(g, id)
    const safe = live(g, 'architect', 'rd')
    const sacrifice = install(g, 'corroder')
    const other = install(g, 'daily_casts')
    exercise(g.score(p), d => {
      assert.ok(!d.options.some(o => o.card === safe.uid))
      return pick(d, sacrifice)
    })
    assert.equal(safe.zone, 'installed')
    assert.equal(sacrifice.zone, id === 'standoff' ? 'discard' : 'installed')
    assert.equal(other.zone, 'installed')
    assert.equal(g.corp.credits, 30)
  }
})
