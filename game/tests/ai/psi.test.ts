import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, decide, type Memory } from '../../ai.ts'
import { observeCards } from '../../ai/revealed.ts'
import { psiMix } from '../../ai/psi.ts'
import { cards } from '../../catalog.ts'
import type { Decision, Piece } from '../../engine/api.ts'
import { psi } from '../../engine/cards/shared/events.ts'
import { policyRoll } from '../../policyRoll.ts'
import type { View } from '../../types.ts'
import { reopen } from '../engine/restore.ts'
import { start } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

type Game = ReturnType<typeof fixture>

// Project the actual sealed menus, including forced bids and payment restrictions.
function contest(g: Game, source: Piece) {
  const game = psi(source.id)(g, source)
  return (reply = 0) => {
    const d = game.next(reply)
    assert.ok(!d.done)
    return decisionView(g, d.value)
  }
}

function pick(v: View, roll: number) {
  return decide(v, 'hard', {}, v.side === 'runner' ? { bellona: 1, adrian_seis: 1 } : { sure_gamble: 3 }, true, roll).action
}

function bids(v: View) {
  return [...new Set([0, 0.25, 0.5, 0.75, 0.99999].map(roll => pick(v, roll).mode))]
}

test('The mixed bid maximizes the worst reply, including asymmetric stakes and restricted budgets', () => {
  assert.deepEqual(psiMix([[1, 0], [0, 3]]), [0.75, 0.25])
  assert.deepEqual(psiMix([[0, 1], [1, 0], [1, 1]]), [0, 0, 1])
  assert.deepEqual(psiMix([[1, 0, 0], [0, 1, 0], [0, 0, 1]]), [1 / 3, 1 / 3, 1 / 3])
})

function vault(credits: number, temporary = 0) {
  const g = fixture()
  const agenda = put(g, 'bellona', 'new')
  agenda.faceup = true
  const source = rez(g, 'adrian_seis', agenda.server)
  g.runner.credits = credits
  g.runner.extraPoints = g.goal - 3
  g.check()
  run(g, undefined, agenda.server).credits = temporary
  return { g, next: contest(g, source) }
}

test('Seis blocks the last affordable winning bid. Run credits can reopen the whole contest', () => {
  const five = vault(5)
  assert.deepEqual(bids(five.next()), [1])
  assert.deepEqual(bids(five.next(1)), [0])
  const six = vault(5, 1)
  assert.deepEqual(bids(six.next()), [2])
  const runner = six.next(2)
  assert.equal(runner.psiBid?.available?.runner, 6)
  assert.deepEqual(bids(runner), [0, 1])
  const seven = vault(5, 2)
  assert.deepEqual(bids(seven.next()), [0, 1, 2])
  assert.deepEqual(bids(seven.next()), [0, 1, 2])
})

test('Cover both affordable winning bids and learn only voluntary, revealed choices when one reply cannot be answered', () => {
  const { next } = vault(5, 1)
  next()
  const v = next(2), bid = v.psiBid!, m: Memory = {}
  let eventCount = 0
  const prior = (credits: number, corp: number) => {
    observeCards({ ...v, events: [], eventCount, psiBid: { ...bid, available: { corp: credits, runner: 6 } } }, m)
    const revealed = { ...v, eventCount: ++eventCount, psiBid: undefined,
      events: [{ kind: 'psi' as const, id: bid.id, uid: bid.uid, at: eventCount, corp, runner: 0 }] }
    observeCards(revealed, m)
    observeCards(revealed, m)
  }
  for (const amount of [1, 1, 0, 1, 1]) prior(2, amount)
  for (let i = 0; i < 8; i++) prior(0, 0)
  const quote = (roll: number) => decide({ ...v, eventCount, events: [] }, 'hard', m, { bellona: 1 }, true, roll).action.mode
  // Spending two leaves too little to steal. Even this strong pattern
  // must leave some probability on zero if the opponent changes bids.
  assert.equal(quote(0.6), 1)
  assert.equal(quote(0.8), 0)
  assert.equal(pick(v, 0.4).mode, 0)
  assert.equal(pick(v, 0.6).mode, 1)
})

test('The Corp forces a miss on the winning HQ card at minimum cost, but will not defend an unaffordable steal', () => {
  function defend(id: string, credits: number) {
    const g = fixture()
    add(g, id)
    const lockdown = add(g, 'hyoubu_precog_manifold')
    g.move(lockdown, 'other')
    lockdown.marks.resolving = 1
    g.runner.credits = credits
    g.runner.extraPoints = g.goal - 2
    g.check()
    run(g)
    return bids(contest(g, lockdown)())
  }
  assert.deepEqual(defend('offworld_office', 0), [1])
  assert.deepEqual(defend('offworld_office', 1), [2])
  assert.deepEqual(defend('bellona', 1), [0])
})

test('A last-click psi lockdown protects only an exposed game point with money left for a bid', () => {
  function mark(where: 'hq' | 'remote', points: 'corp' | 'runner' | 'neither', bank = 6, guarded = false) {
    const g = fixture()
    g.active = 'corp'
    const source = add(g, 'hyoubu_precog_manifold')
    const target = where === 'hq' ? add(g, 'offworld_office') : put(g, 'offworld_office', 'new')
    if (target.server) target.counters.advancement = 2
    if (guarded) rez(g, 'palisade', target.server)
    if (points !== 'neither') g[points].extraPoints = g.goal - 2
    g.check()
    g.corp.clicks = 1
    g.corp.credits = bank
    const choose = (d: Decision) => {
      const v = decisionView(g, d)
      return v.actions.findIndex(a => a.key === pick(v, 0).key)
    }
    const options = [...g['basics']('corp')]
    const action = options[choose({ side: 'corp', phase: 'action', options })]
    if (action.card !== source.uid) return false
    play(action.exec!(), choose)
    return !!source.marks[target.server ?? 'hq']
  }
  assert.ok(mark('hq', 'runner'))
  assert.ok(mark('remote', 'runner'))
  assert.ok(mark('remote', 'corp'))
  assert.ok(!mark('remote', 'neither'))
  assert.ok(!mark('remote', 'runner', 6, true))
  assert.ok(!mark('hq', 'runner', 0))
})

test('A sealed bid cannot change the other pilot’s roll. Repeating a decision never draws engine randomness', () => {
  const project = (first: number) => {
    const { g, next } = vault(7)
    next()
    const v = next(first)
    const roll = policyRoll('same-deal', v, g.decisionNumber)
    const withoutHistory = { ...v, events: [], log: [], logMessages: [], logCount: 0, eventCount: 0 }
    assert.equal(policyRoll('same-deal', withoutHistory, g.decisionNumber), roll)
    const chooseBid = () => choose(v, 'hard', {}, { bellona: 1, adrian_seis: 1 }, true, roll)
    const key = chooseBid()
    assert.equal(chooseBid(), key)
    const varied = new Set(Array.from({ length: 40 }, (_, i) => pick(v, policyRoll('same-deal', v, g.decisionNumber, String(i))!).mode))
    assert.equal(varied.size, 3)
    return [roll, v.actions.find(a => a.key === key)!.mode, g.random(100000)]
  }
  assert.deepEqual(project(0), project(2))
  assert.equal(project(1)[2], vault(7).g.random(100000))
})

test('Two runs against the same Seis give each bidder fresh rolls despite timing stops and cold recovery', () => {
  function playTurn(manual: boolean) {
    let g = fixture()
    const source = rez(g, 'adrian_seis', 'hq')
    g.corp.badPub = 1
    start(g)
    const seats = ['corp', 'runner'] as const
    if (manual) for (const side of seats) g.apply(side, 'windows')
    const bids: number[] = [], actions: number[] = []
    let funding = 0
    function next() {
      for (let n = 0; n < 20; n++) {
        const v = g.project(g.actingSeat)
        if (v.psiBid || v.phase === 'action') return v
        if (v.funding) funding++
        const pass = v.actions.find(a => v.funding ? a.mode === 1 : a.kind === 'continue')
        assert.ok(pass)
        g.apply(v.side, pass.key)
      }
      throw Error('Run did not reach a bid or the next action')
    }
    const roll = (v: View) => {
      const sample = policyRoll('same-deal', v, g.decisionNumber)
      assert.ok(sample !== undefined)
      return sample
    }
    // An intervening click separates the ordinary action and psi counters.
    for (const kind of ['run', 'credit', 'run']) {
      const v = next()
      assert.equal(v.side, 'runner')
      actions.push(roll(v))
      g.apply('runner', v.actions.find(a => a.kind === kind && (kind !== 'run' || a.server === 'hq'))!.key)
      if (kind !== 'run') continue
      for (const side of seats) {
        const bid = next()
        assert.equal(bid.side, side)
        assert.equal(bid.psiBid?.uid, source.uid)
        assert.equal(g.decisionNumber, Math.floor(bids.length / 2))
        const sample = roll(bid)
        bids.push(sample)
        if (manual) {
          g.apply(side, 'hold')
          g.apply(side, 'hold')
          g = reopen(g)
          assert.equal(roll(g.project(side)), sample)
        }
        // Matching bids leave Seis installed for the next run.
        g.apply(side, g.project(side).actions.find(a => a.mode === 1)!.key)
      }
    }
    actions.push(roll(next()))
    assert.equal(funding, manual ? 2 : 0)
    assert.equal(new Set(bids).size, 4)
    assert.equal(new Set(actions).size, 4)
    return { bids, actions, credits: [g.corp.credits, g.runner.credits] }
  }
  assert.deepEqual(playTurn(true), playTurn(false))
})

test('A broke Corp lets the Runner choose which side of Adrian Seis to access', () => {
  function attack(prize: boolean) {
    const g = fixture()
    const source = rez(g, 'adrian_seis', 'new')
    if (prize) put(g, 'offworld_office', source.server).faceup = true
    g.runner.credits = cards.adrian_seis.trash! + 1
    g.corp.credits = 0
    run(g, undefined, source.server)
    const next = contest(g, source)
    next()
    return bids(next())
  }
  assert.deepEqual(attack(true), [0])
  assert.deepEqual(attack(false), [1])
})

test('Every Skirmish tier mixes bids for a possible game-winning steal from HQ', () => {
  const g = fixture()
  const source = rez(g, 'adrian_seis', 'hq')
  add(g, 'offworld_office')
  g.runner.extraPoints = g.goal - 2
  g.corp.credits = 5
  g.check()
  run(g, undefined, 'hq')
  const next = contest(g, source)
  const corp = next(), runner = next(1)
  for (const v of [corp, runner]) {
    const tiers = v.side === 'corp' ? [-1, -0.5, 0, 0.5, 1, 1.5, 2] : [0, 0.5, 1, 1.5, 2]
    for (const tier of tiers) {
      const modes = [0, 0.5, 0.999].map(roll => decide(v, tier, {}, undefined, true, roll).action.mode)
      assert.deepEqual(modes, [0, 1, 2])
    }
    assert.deepEqual(bids(v), [0, 1, 2])
    assert.equal(choose(v, 1, {}, undefined, false, 0), choose(v, 1, {}, undefined, false, 0.999))
  }
})

test('A core hit is worth more near a damage threshold and can give the Runner a live reward', () => {
  function score(limit: number, credits: number, threat = false, esa?: 'ready' | 'used') {
    const g = fixture(undefined, esa && 'esa_afontov_eco_insurrectionist')
    const agenda = add(g, 'see_how_they_run')
    g.addToScore(agenda, 'corp')
    g.active = 'corp'
    g.corp.clicks = 0
    g.corp.credits = credits
    g.runner.credits = 0
    g.runner.tags = 1
    g.runner.core = 5 - limit
    add(g, 'sure_gamble')
    if (threat) add(g, 'end_of_the_line')
    if (esa === 'used') g.runner.identity.marks.used = g.serial
    return bids(contest(g, agenda)())
  }
  assert.deepEqual(score(5, 2), [0])
  assert.deepEqual(score(3, 2), [1])
  assert.deepEqual(score(4, 2, true), [1])
  assert.deepEqual(score(5, 10), [1])
  assert.deepEqual(score(5, 10, false, 'ready'), [0])
  assert.deepEqual(score(5, 10, false, 'used'), [1])
})

test('A redirect needs real resistance. Konjin picks the stopping ice even when a cheap encounter comes first', () => {
  for (const id of ['letheia_nisei', 'konjin']) for (const defended of [false, true]) {
    const g = fixture()
    const target = put(g, 'offworld_office', 'new')
    const source = rez(g, id, target.server)
    const site = id === 'konjin' ? 'rd' : target.server
    if (defended) {
      add(g, 'sure_gamble')
      rez(g, 'tithe', site)
      rez(g, 'palisade', site)
    }
    g.runner.extraPoints = g.goal - 2
    g.runner.credits = 0
    g.check()
    run(g, undefined, target.server)
    const next = contest(g, source)
    assert.deepEqual(bids(next()), [defended ? 1 : 0])
    next(1)
    if (id === 'letheia_nisei') assert.equal(pick(next(), 0).answer, defended)
    else if (defended) assert.equal(pick(next(), 0).id, 'palisade')
  }
})

test('Konjin can threaten a flatline on an empty server before the Runner can jack out', () => {
  const g = fixture()
  const source = rez(g, 'konjin', 'archives')
  rez(g, 'palisade', 'hq')
  rez(g, 'tithe', 'rd')
  g.runner.credits = 1
  run(g, source)
  const next = contest(g, source)
  assert.deepEqual(bids(next()), [2])
  next(2)
  assert.equal(pick(next(), 0).id, 'tithe')
})

test('See How They Run avoids funding a core hit when both outcomes already win, or the follow-up needs every credit', () => {
  const price = cards.end_of_the_line.cost!
  function score(hand: number, credits: number) {
    const g = fixture()
    const agenda = add(g, 'see_how_they_run')
    g.addToScore(agenda, 'corp')
    add(g, 'end_of_the_line')
    g.active = 'corp'
    g.corp.credits = credits
    g.corp.clicks = 1
    g.runner.tags = 1
    for (let i = 0; i < hand; i++) add(g, 'sure_gamble')
    return bids(contest(g, agenda)())
  }
  assert.deepEqual(score(0, price + 2), [0])
  assert.deepEqual(score(4, price), [0])
  assert.ok(score(4, price + 2).length > 1)
  assert.ok(score(5, price).length > 1)
})
