import assert from 'node:assert/strict'
import test from 'node:test'
import { pointTotal } from '../../engine/playerStats.ts'
import { add, agenda, exercise, fixture, install, live, pass, pick } from '../rulings/corpRulingsHelpers.ts'

test('Genotyping mills exactly two cards and recycles four, including a card just milled', () => {
  const g = fixture()
  const archive = Array.from({ length: 4 }, () => add(g, 'ice_wall', 'discard'))
  const top = g.corp.deck.slice(0, 3)
  const op = add(g, 'genotyping')
  exercise(g.play(op), d => pick(d, top[0], ...archive))
  assert.ok(op.marks.removed)
  assert.equal(top[1].zone, 'discard')
  assert.equal(top[2].zone, 'deck')
  assert.equal(top[0].zone, 'deck')
  assert.deepEqual(archive.map(p => p.zone), ['deck', 'deck', 'deck', 'discard'])
})

test('Distract the Masses pays the Runner, trashes two HQ cards and recycles two selected Archives cards', () => {
  const g = fixture()
  const [a, b] = g.corp.hand
  const old = add(g, 'hedge_fund', 'discard')
  const op = add(g, 'distract_the_masses')
  const credits = g.runner.credits
  exercise(g.play(op), d => pick(d, old, a, b))
  assert.equal(g.runner.credits, credits + 2)
  assert.equal(a.zone, 'deck')
  assert.equal(b.zone, 'discard')
  assert.equal(old.zone, 'deck')
  assert.ok(op.marks.removed)
})

test('Special Report replaces only the selected cards, refreshing their hidden identities in the shuffle', () => {
  const g = fixture()
  const [a, b, keep] = g.corp.hand
  const before = [a.uid, b.uid, keep.uid]
  const length = g.corp.hand.length
  exercise(g.play(add(g, 'special_report')), d => pick(d, a, b, /Done|Finish|Decline/))
  assert.notEqual(a.uid, before[0])
  assert.notEqual(b.uid, before[1])
  assert.equal(keep.uid, before[2])
  assert.equal(keep.zone, 'hand')
  assert.equal(g.corp.hand.length, length)
})

test('Myōshu scores two points only after scoring a previously installed agenda', () => {
  const g = fixture()
  const first = agenda(g, 'hostile_takeover')
  const op = add(g, 'myoshu')
  exercise(g.score(first))
  exercise(g.play(op))
  assert.equal(op.zone, 'hand')
  const older = agenda(g, 'hostile_takeover')
  g.serial++
  exercise(g.score(older))
  const points = pointTotal(g, g.corp)
  exercise(g.play(op))
  assert.ok(g.corp.scored.includes(op))
  assert.equal(pointTotal(g, g.corp), points + 2)
})

test('A reprisal can return the target to the stack, deal meat damage or deal core damage, then leaves the game', () => {
  for (const id of ['threat_assessment', 'wake_up_call', 'riot_suppression']) {
    const g = fixture()
    g.flags.lastTrash = 1
    g.corp.credits = 10
    const target = install(g, 'kati_jones')
    const grip = g.runner.hand.length
    const op = add(g, id)
    exercise(g.play(op), d => pick(d, target, /Top of stack|damage/i))
    assert.ok(op.marks.removed, id)
    assert.equal(g.runner.tags, 0)
    assert.equal(g.flags.nextClicks ?? 0, 0)
    if (id === 'threat_assessment') assert.equal(g.runner.deck[0], target)
    else {
      assert.equal(target.zone, 'installed')
      assert.equal(g.runner.hand.length, grip - (id === 'wake_up_call' ? 4 : 1))
      assert.equal(g.runner.core, id === 'riot_suppression' ? 1 : 0)
    }
  }
})

test('Accepting An Offer You Can’t Refuse runs the chosen central without allowing a jack out', () => {
  const g = fixture()
  install(g, 'ice_wall', 'archives')
  const op = add(g, 'an_offer_you_cant_refuse')
  exercise(g.play(op), d => {
    assert.ok(!d.options.some(o => o.label === 'Jack out'))
    return g.run ? pass(d) : pick(d, 'Archives', 'Yes')
  })
  assert.equal(g.flags['success:archives'], 1)
  assert.equal(op.zone, 'discard')
  assert.equal(pointTotal(g, g.corp), 0)
})

test('Kill Switch fires when the Corp scores and stays in play until another current replaces it', () => {
  const g = fixture()
  g.corp.credits = 20
  const k = add(g, 'kill_switch')
  exercise(g.play(k))
  exercise(g.score(agenda(g, 'hostile_takeover')))
  assert.equal(g.runner.core, 1)
  assert.equal(k.zone, 'other')
  exercise(g.play(add(g, 'lag_time')))
  exercise(g.score(agenda(g, 'hostile_takeover')))
  assert.equal(k.zone, 'discard')
  assert.equal(g.runner.core, 1)
})

test('Paywall pays for each success, but a failed run never pays', () => {
  const g = fixture()
  live(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'paywall_implementation')))
  const credits = g.corp.credits
  g.active = 'runner'
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.corp.credits, credits)
  for (const i of [1, 2]) {
    exercise(g.makeRun('archives'), pass)
    assert.equal(g.corp.credits, credits + i)
  }
})

test('Targeted Marketing pays for every faceup install of the named title until replaced', () => {
  const g = fixture()
  const ad = add(g, 'targeted_marketing')
  exercise(g.play(ad), d => pick(d, 'Daily Casts'))
  const credits = g.corp.credits
  install(g, 'kati_jones')
  assert.equal(g.corp.credits, credits)
  for (const i of [1, 2]) {
    install(g, 'daily_casts')
    assert.equal(g.corp.credits, credits + 10 * i)
  }
  exercise(g.play(add(g, 'paywall_implementation')))
  const after = g.corp.credits
  install(g, 'daily_casts')
  assert.equal(ad.zone, 'discard')
  assert.equal(g.corp.credits, after)
})

test('Rolling Brownout taxes both sides and pays the Corp for only the first Runner event per turn', () => {
  const g = fixture()
  g.corp.credits = g.runner.credits = 20
  exercise(g.play(add(g, 'rolling_brownout')))
  const credits = g.corp.credits
  exercise(g.play(add(g, 'hedge_fund')))
  assert.equal(g.corp.credits, credits + 3)
  g.active = 'runner'
  for (const i of [1, 2]) {
    exercise(g.play(add(g, 'sure_gamble')))
    assert.equal(g.corp.credits, credits + 4)
    assert.equal(g.runner.credits, 20 + 3 * i)
  }
})

test('Declining a run toll or being unable to pay for An Offer still awards the Corp a point', () => {
  for (const payment of ['decline', 'short', 'pay']) {
    const g = fixture()
    live(g, 'cold_site_server', 'archives').counters.power = 1
    g.runner.clicks = payment === 'short' ? 0 : 1
    const op = add(g, 'an_offer_you_cant_refuse')
    const credits = g.runner.credits
    exercise(g.play(op), d => {
      if (g.run) return pass(d)
      if (d.side === 'corp') return pick(d, 'Archives')
      assert.match(d.prompt || '', /pay/i)
      return pick(d, payment === 'pay' ? 'Yes' : 'No')
    })
    if (payment === 'pay') {
      assert.equal(g.flags['success:archives'], 1)
      assert.equal(g.runner.credits, credits - 1)
      assert.equal(op.zone, 'discard')
    } else {
      assert.equal(g.runner.credits, credits)
      assert.equal(g.flags.runs, undefined)
      assert.ok(g.corp.scored.includes(op))
      assert.equal(pointTotal(g, g.corp), 1)
    }
  }
})
