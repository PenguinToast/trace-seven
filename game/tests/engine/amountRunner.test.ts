import assert from 'node:assert/strict'
import test from 'node:test'
import type { Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import { board, add, exercise, install, live, pass, pick, run, use } from '../rulings/legacyBoardHelpers.ts'

function chooseSuggestion(value: number, ordinary: (d: Decision) => number = pass) {
  return (d: Decision) => {
    if (!d.options.some(o => o.amountOffer)) return ordinary(d)
    const selected = d.options.filter(o => o.amountOffer?.preferred)
    assert.equal(selected.length, 1)
    assert.equal(selected[0].amountOffer!.value, value)
    return d.options.indexOf(selected[0])
  }
}

test('Medium and Nerve Agent suggest taking their free extra accesses without spending virus counters', () => {
  for (const hq of [false, true]) {
    const g = board(), source = install(g, hq ? 'nerve_agent' : 'medium')
    source.counters.virus = 4
    for (let n = 0; n < 5; n++) add(g, 'hostile_takeover', hq ? 'hand' : 'deck')
    exercise(g.makeRun(hq ? 'hq' : 'rd'), chooseSuggestion(4))
    assert.equal(g.runner.scored.length, 5)
    assert.equal(source.counters.virus, 5)
  }
})

test('Counter Surveillance suggests all the accesses it already paid for', () => {
  const g = board(), tool = install(g, 'counter_surveillance')
  g.runner.tags = 4
  for (let i = 0; i < 4; i++) add(g, 'hostile_takeover', 'deck')
  use(g, tool, d => {
    if (d.options.some(o => o.amountOffer)) {
      assert.equal(g.runner.credits, 26)
      return chooseSuggestion(4)(d)
    }
    return d.phase === 'choice' ? pick(d, 'R&D') : pass(d)
  })
  assert.equal(g.runner.credits, 26)
  assert.equal(g.runner.scored.length, 4)
  assert.equal(tool.zone, 'discard')
})

test('Severnius suggests one pair from a large grip and earns one extra access', () => {
  const g = board(), tool = install(g, 'severnius_stim_implant')
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  for (let i = 0; i < 3; i++) add(g, 'hostile_takeover', 'deck')
  use(g, tool, chooseSuggestion(2, d => d.phase === 'choice' ? pick(d, 'R&D') : pass(d)))
  assert.equal(g.runner.hand.length, 4)
  assert.equal(g.runner.scored.length, 2)
})

test('Misdirection suggests clearing every affordable tag even when some must remain', () => {
  const g = board(), tool = install(g, 'misdirection')
  g.runner.tags = 8
  g.runner.credits = 5
  use(g, tool, chooseSuggestion(5))
  assert.equal(g.runner.tags, 3)
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.clicks, 2)
})

test('The suggested Bank Job and Jackpot withdrawals cash out their entire remaining balance', () => {
  const g = board(), bank = install(g, 'bank_job'), jackpot = install(g, 'jackpot')
  bank.counters.credit = 3
  jackpot.counters.credit = 6
  const agenda = install(g, 'project_atlas', 'new')
  exercise(g.makeRun(agenda.server!), chooseSuggestion(3))
  assert.equal(g.runner.credits, 33)
  assert.equal(bank.zone, 'discard')
  assert.equal(agenda.zone, 'installed')
  exercise(g.makeRun(agenda.server!), chooseSuggestion(6))
  assert.equal(g.runner.credits, 39)
  assert.equal(jackpot.zone, 'discard')
  assert.equal(agenda.zone, 'scored')
})

test('RNG Key leaves the guess unset whether the next card matches or not', () => {
  for (const top of ['hedge_fund', 'ice_wall']) {
    const g = board(), key = install(g, 'rng_key')
    add(g, top, 'deck')
    exercise(g.makeRun('rd'), d => {
      if (d.focus !== key) return pass(d)
      if (!d.options.some(o => o.mode === 5)) return pick(d, /^Gain/)
      const amounts = d.options.filter(o => typeof o.mode === 'number')
      assert.ok(amounts.every(o => o.amountOffer?.deliberate && !o.amountOffer.preferred))
      return d.options.findIndex(o => o.mode === 5)
    })
    assert.equal(g.runner.credits, top === 'hedge_fund' ? 33 : 30)
  }
})

test('Baklan suggests the encountered ice strength and derezzes it at that threshold', () => {
  const g = board(), baklan = install(g, 'baklan_bochkin'), ice = live(g, 'ice_wall', 'rd')
  run(g).ice = ice
  ice.counters.advancement = 2
  baklan.counters.power = 6
  const [offer] = registry[baklan.id].abilities!(g, baklan, 'runner', 'encounter-ice')
  exercise(offer.exec!(), chooseSuggestion(3))
  assert.equal(ice.rezzed, false)
  assert.equal(baklan.zone, 'discard')
  assert.equal(g.runner.tags, 1)
})

test('Brute Force Hack suggests enough to derez a real target and ignores cheaper unrezzed ice', () => {
  const g = board(), hidden = install(g, 'ice_wall', 'hq'), target = live(g, 'enigma', 'rd')
  exercise(g.play(add(g, 'brute_force_hack')), chooseSuggestion(3))
  assert.equal(g.runner.credits, 27)
  assert.equal(g.runner.clicks, 3)
  assert.equal(target.rezzed, false)
  assert.equal(hidden.rezzed, false)
})

test('Ghosttongue gives Brute Force Hack a second target at the same zero payment', () => {
  const g = board(), free = live(g, 'pop_up_window', 'hq'), wall = live(g, 'ice_wall', 'rd')
  add(g, 'sure_gamble')
  install(g, 'ghosttongue')
  exercise(g.play(add(g, 'brute_force_hack')), chooseSuggestion(1, d => pick(d, wall)))
  assert.equal(g.runner.credits, 30)
  assert.equal(free.rezzed, true)
  assert.equal(wall.rezzed, false)
})

test('Bribery suggests zero surcharge on an unprotected board and still runs', () => {
  const g = board(), agenda = add(g, 'project_atlas')
  exercise(g.play(add(g, 'bribery')), chooseSuggestion(0, d => d.phase === 'choice' ? pick(d, 'HQ') : pass(d)))
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.runner.credits, 30)
})

test('Bribery prices the surcharge from the public credit pool regardless of which ice is hidden', () => {
  for (const id of ['ice_wall', 'enigma']) {
    const g = board(), ice = install(g, id, 'hq'), prize = add(g, 'project_atlas')
    g.corp.credits = 3
    exercise(g.play(add(g, 'bribery')), chooseSuggestion(4, d => !g.run ? pick(d, 'HQ') : pass(d)))
    assert.equal(ice.rezzed, false)
    assert.equal(prize.zone, 'scored')
    assert.equal(g.runner.credits, 26)
  }
})

test('A grouped trash trigger suggests the full virus reward', () => {
  for (const id of ['consume', 'friday_chip']) {
    const g = board(), source = install(g, id)
    const cards = Array.from({ length: 5 }, () => add(g, 'hedge_fund'))
    exercise(g.trashMany(cards, 'runner'), chooseSuggestion(5))
    assert.ok(cards.every(p => p.zone === 'discard'))
    assert.equal(source.counters.virus, 5)
  }
})
