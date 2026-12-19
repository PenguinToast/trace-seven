import assert from 'node:assert/strict'
import test from 'node:test'
import type { Decision } from '../../engine/api.ts'
import { add, exercise, fixture, install, live, pass, pick, start, step, use } from '../rulings/corpRulingsHelpers.ts'

function suggested(d: Decision, expected: number) {
  const amounts = d.options.filter(o => o.amountOffer?.preferred)
  assert.deepEqual(amounts.map(o => o.mode), [expected])
  return d.options.indexOf(amounts[0])
}

test('IP Enforcement suggests the printed price of the most valuable affordable stolen agenda', () => {
  for (const funds of [2, 5]) {
    const g = fixture()
    const small = add(g, 'hostile_takeover')
    const large = add(g, 'global_food_initiative')
    g.addToScore(small, 'runner')
    g.addToScore(large, 'runner')
    g.runner.tags = 4
    g.corp.credits = funds
    const x = funds === 2 ? 1 : 3
    const recovered = funds === 2 ? small : large
    exercise(g.play(add(g, 'ip_enforcement')), d => d.prompt?.startsWith('Pay X')
      ? suggested(d, x) : pick(d, recovered))
    assert.equal(g.runner.tags, 4 - x)
    assert.equal(g.corp.credits, funds - x)
    assert.equal(recovered.zone, 'installed')
    assert.equal(recovered.counters.advancement, 1)
  }
})

test('Psychographics suggests just enough to win, or the smallest reachable score otherwise', () => {
  for (const win of [false, true]) {
    const g = fixture()
    const op = add(g, 'psychographics')
    const small = install(g, 'hostile_takeover', 'new')
    const large = install(g, 'offworld_office', 'new')
    live(g, 'sansan_city_grid', large.server!)
    small.counters.advancement = large.counters.advancement = 1
    g.runner.tags = 5
    if (win) g.corp.extraPoints = g.goal - 2
    start(g)
    step(g, 'play', op)
    const amounts = g.project('corp').actions.filter(a => a.amountOffer?.preferred)
    assert.deepEqual(amounts.map(o => o.mode), [win ? 2 : 1])
    assert.equal(g.project('runner').actions.length, 0)
    const credits = g.corp.credits, target = win ? large : small
    g.apply('corp', amounts[0].key)
    step(g, 'select', target)
    assert.equal(g.corp.credits, credits - (win ? 2 : 1))
    assert.equal(target.counters.advancement, g.advancement(target))
    step(g, 'score', target)
    assert.equal(g.winner, win ? 'corp' : undefined)
  }
})

test('IP Enforcement preserves credits and tags if no printed point value can be reached', () => {
  const g = fixture()
  const large = add(g, 'global_food_initiative')
  g.addToScore(large, 'runner')
  g.runner.tags = 2
  const balance = g.corp.credits
  exercise(g.play(add(g, 'ip_enforcement')), d => suggested(d, 0))
  assert.equal(g.corp.credits, balance)
  assert.equal(g.runner.tags, 2)
  assert.ok(g.runner.scored.includes(large))
})

test('A scoring lock or too few tags leaves Psychographics uncommitted and ice remains a valid target', () => {
  for (const lock of [false, true]) {
    const g = fixture()
    const agenda = install(g, 'project_atlas', 'new')
    const wall = install(g, 'ice_wall', 'rd')
    g.runner.tags = lock ? 4 : 2
    if (lock) agenda.marks.noScore = g.serial
    exercise(g.play(add(g, 'psychographics')), d => {
      assert.ok(!d.options.some(o => o.amountOffer?.preferred))
      return pick(d, '1', wall)
    })
    assert.equal(wall.counters.advancement, 1)
    assert.equal(agenda.counters.advancement ?? 0, 0)
  }
})

test('Focus Group suggests the reachable requirement only after revealing the grip', () => {
  const g = fixture()
  g.flags.lastSuccess = 1
  const target = install(g, 'project_atlas', 'new')
  target.counters.advancement = 1
  for (let n = 0; n < 3; n++) add(g, 'sure_gamble')
  const operation = add(g, 'focus_group')
  const funds = g.corp.credits - g.playCost(operation)
  exercise(g.play(operation), d => {
    if (d.prompt?.includes('how many')) return suggested(d, 2)
    assert.ok(!d.options.some(o => o.amountOffer?.preferred))
    return pick(d, target, /^event$/i)
  })
  assert.equal(g.corp.credits, funds - 2)
  assert.ok(g.canScore(target))
})

test('Fast Break reserves the next mandatory draw', () => {
  const g = fixture()
  for (let n = 0; n < 3; n++) g.addToScore(add(g, 'hostile_takeover'), 'runner')
  g.corp.deck.length = 2
  exercise(g.play(add(g, 'fast_break')), d => d.prompt === 'Draw' ? suggested(d, 1) : pass(d))
  assert.equal(g.corp.deck.length, 1)
})

test('Withdrawing suggests taking all hosted credits', () => {
  for (const id of ['sealed_vault', 'long_term_investment']) {
    const g = fixture()
    const p = live(g, id)
    p.counters.credit = 8
    g.corp.clicks = 1
    const balance = g.corp.credits
    use(g, p, d => suggested(d, 8), id === 'sealed_vault' ? 1 : 0)
    assert.equal(p.counters.credit, 0)
    assert.equal(g.corp.credits, balance + 8)
  }
})

test('Bigger Picture takes all available credits without consuming surplus tags', () => {
  for (const funds of [0, 7, 31]) {
    const g = fixture()
    g.runner.tags = 6
    g.runner.credits = funds
    const balance = g.corp.credits
    const tags = funds === 0 ? 0 : funds === 7 ? 2 : 6
    exercise(g.play(add(g, 'bigger_picture')), d => {
      const take = d.options.findIndex(o => o.mode === 'take')
      return take >= 0 ? take : suggested(d, tags)
    })
    assert.equal(g.runner.tags, 6 - tags)
    assert.equal(g.runner.credits, funds > 30 ? 1 : 0)
    assert.equal(g.corp.credits, balance + Math.min(30, funds))
  }
})

test('Ad Blitz budgets for the cheapest eligible campaigns after paying X', () => {
  for (const taxed of [false, true]) {
    const g = fixture()
    if (taxed) install(g, 'donut_taganes')
    g.corp.clicks = 3
    g.corp.credits = 6
    const a = add(g, 'pad_campaign')
    const b = add(g, 'pad_campaign', 'discard')
    const costly = add(g, 'adonis_campaign')
    exercise(g.play(add(g, 'ad_blitz')), d =>
      d.prompt?.includes('how many') ? suggested(d, taxed ? 1 : 2) : pick(d, a, b, /New remote/i))
    assert.equal(g.corp.credits, taxed ? 2 : 0)
    assert.equal(costly.zone, 'hand')
    assert.ok(a.rezzed)
    if (taxed) assert.equal(b.zone, 'discard')
    else assert.ok(b.rezzed && a.server !== b.server)
  }
})

test('Recruiting Trip suggests the same amount whether or not R&D contains a Sysop', () => {
  for (const id of ['marcus_batty', 'hedge_fund', undefined]) {
    const g = fixture()
    g.corp.deck.length = 0
    const top = id && add(g, id, 'deck')
    const balance = g.corp.credits
    exercise(g.play(add(g, 'recruiting_trip')), d =>
      d.prompt?.includes('how many') ? suggested(d, id ? 1 : 0) : top ? pick(d, top) : pass(d))
    assert.equal(g.corp.credits, balance - (id ? 1 : 0))
    if (top) assert.equal(top.zone, id === 'marcus_batty' ? 'hand' : 'deck')
  }
})
