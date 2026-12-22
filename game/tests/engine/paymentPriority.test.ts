import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, label, next, play, put, rez, run, use } from '../rulings/rigCases.ts'
import type { Decision } from '../../engine/api.ts'
import { cardMention, cardName } from '../../engine/messages.ts'
import { needPayment } from '../../engine/requirements.ts'

const automatic = () => assert.fail('Unexpected payment choice')
const spend = (d: Decision, amount: number) => d.options.findIndex(a => a.mode === amount)

test('ordinary run payments offer to save stealth for Penrose, which spends recurring stealth before stored credits', () => {
  const g = fixture()
  const penrose = put(g, 'penrose'), toolkit = put(g, 'penumbral_toolkit')
  const mantle = put(g, 'mantle'), cezve = put(g, 'cezve')
  const r = run(g, rez(g, 'whitespace'))
  r.phase = 'encounter-ice'
  r.credits = 1
  const pool = g.runner.credits
  let asked = false
  play(g.fund('runner', 4, { purpose: 'ability', target: penrose }), d => {
    asked = true
    const source = d.funding!.sources.find(s => s.assigned === undefined)!
    return spend(d, source.suggested!)
  })
  assert(asked)
  assert.deepEqual([r.credits, cezve.counters.credit, g.runner.credits], [0, 0, pool - 1])
  assert.deepEqual([mantle.counters.credit, toolkit.counters.credit], [1, 4])
  use(g, penrose, r.phase, automatic)
  assert.deepEqual([mantle.counters.credit, toolkit.counters.credit, g.runner.credits], [0, 4, pool - 1])
  for (const seat of ['runner', 'corp'] as const) {
    const rig = g.project(seat).rig
    const types = rig.filter(f => f.stealthCredit).map(f => [f.id, !!f.recurringCredit])
    assert.deepEqual(types, [[toolkit.id, false], [mantle.id, true]])
  }
})

test('Touchstone funds ordinary breaks before the pool when the Runner has no Stealth costs', () => {
  const g = fixture()
  const stone = put(g, 'touchstone'), target = put(g, 'lobisomem')
  stone.counters.credit = 7
  g.runner.credits = 9
  run(g)
  for (const amount of [5, 2]) play(g.fund('runner', amount, { purpose: 'ability', target }), automatic)
  assert.deepEqual([stone.counters.credit, g.runner.credits], [0, 9])
})

test('with an empty pool the Runner can still trade run credits for Stealth until the split is forced', () => {
  const g = fixture(), stone = put(g, 'touchstone'), target = put(g, 'penrose')
  const r = run(g)
  r.credits = 1
  stone.counters.credit = 2
  g.runner.credits = 0
  play(g.fund('runner', 1, { purpose: 'ability', target }), d => {
    assert.deepEqual(d.funding?.sources.map(s => s.suggested), [1, 0])
    return spend(d, 0)
  })
  assert.deepEqual([r.credits, stone.counters.credit], [1, 1])
  play(g.fund('runner', 2, { purpose: 'ability', target }), automatic)
  assert.deepEqual([r.credits, stone.counters.credit], [0, 0])
})

test('Aircheck keeps the pool locked and spends its expiring stealth before the Toolkit', () => {
  const g = fixture(), toolkit = put(g, 'penumbral_toolkit')
  const asset = add(g, 'regolith_mining_license')
  const pool = g.runner.credits
  const aircheck = add(g, 'aircheck')
  assert.equal(g.project('runner').runner.hand.find(f => f.uid === aircheck.uid)!.stealthCredit, undefined)
  play(g.play(aircheck), d => {
    if (d.phase !== 'access') return next(d)
    assert.ok(g.project('corp').runner.other.find(f => f.uid === aircheck.uid)!.stealthCredit)
    assert.equal(g.money('runner', 'trash', asset), 8)
    const short = needPayment(g, 'runner', 9, 'trash', asset)!
    assert.deepEqual(cardMention(short, aircheck.card), cardName(aircheck))
    const stealth = needPayment(g, 'runner', 9, 'stealth')!
    assert(!cardMention(stealth, aircheck.card))
    return label(d, /Trash/)
  })
  assert.equal(asset.zone, 'discard')
  assert.equal(g.runner.credits, pool - 1)
  assert.equal(toolkit.counters.credit, 4)
})

test('a later source can earn The Twinning, but only a rezzed, unused Shackleton Grid warns of damage', () => {
  const g = fixture(), grid = put(g, 'shackleton_grid', 'hq')
  const toolkit = put(g, 'penumbral_toolkit'), twin = put(g, 'the_twinning')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  run(g).credits = 1
  let offers = 0
  const pay = () => play(g.fund('runner', 1), d => {
    if (!d.funding) return label(d, /^Yes/)
    offers++
    assert.equal(d.funding.warning, grid.rezzed ? grid.id : undefined)
    assert.deepEqual(d.funding.sources.find(s => s.uid === toolkit.uid)?.rewards, [twin.id])
    assert.equal(d.funding.sources.find(s => s.suggested)?.kind, grid.rezzed ? 'pool' : 'run')
    return spend(d, 1)
  })
  pay() // Take the run credit and leave the bonus available.
  play(g.rez(grid, Infinity))
  pay() // Use the Toolkit and resolve both effects.
  assert.equal(offers, 2)
  assert.equal(twin.counters.power, 1)
  assert.equal(g.runner.hand.length, 0)
  play(g.fund('runner', 1), automatic)
  assert.equal(toolkit.counters.credit, 2)
})

test('one payment can earn separate bonuses from a companion and hardware', () => {
  const g = fixture(), taka = put(g, 'trickster_taka'), keiko = put(g, 'keiko')
  const back = put(g, 'the_back'), stone = put(g, 'touchstone'), target = put(g, 'unity')
  const twin = put(g, 'the_twinning')
  g.serial++
  delete g.flags.companion
  taka.counters.credit = stone.counters.credit = 1
  const pool = g.runner.credits
  run(g)
  play(g.fund('runner', 2, { purpose: 'ability', target }), d => {
    if (!d.funding) return next(d)
    const sources = d.funding.sources
    if (sources[0].assigned === undefined) {
      assert.deepEqual(sources.map(s => s.rewards), [[keiko.id, twin.id], [back.id, twin.id], undefined])
      assert.deepEqual(sources.map(s => s.suggested), [0, 0, 2])
    }
    return spend(d, 1)
  })
  assert.equal(g.runner.credits, pool + 1)
  assert.equal(back.counters.power, 1)
  assert.equal(twin.counters.power, 1)
})

test('installing The Twinning offers a choice without changing the usual payment order', () => {
  for (const amount of [0, 1]) {
    const g = fixture(), poemu = put(g, 'paladin_poemu'), twin = add(g, 'the_twinning')
    poemu.counters.credit = 2
    play(g.install(twin), d => {
      assert.deepEqual(d.funding?.sources.map(s => s.suggested), [2, 1])
      assert(!d.funding?.sources.some(s => s.rewards || 'forfeitsReward' in s))
      return spend(d, amount)
    })
    assert.equal(poemu.counters.credit, 2 - amount)
    assert.equal(twin.counters.power ?? 0, 0)
    play(g.install(add(g, 'buzzsaw')), automatic)
    assert.equal(twin.counters.power ?? 0, amount ? 0 : 1)
  }
})

test('a spent or unavoidable first use needs no install decision', () => {
  for (const alreadySpent of [false, true]) {
    const g = fixture(), poemu = put(g, 'paladin_poemu')
    poemu.counters.credit = 2
    if (alreadySpent) g.flags.spendInstalled = 1
    else g.runner.credits = 2
    play(g.install(add(g, 'the_twinning')), automatic)
    assert.equal(poemu.counters.credit, 0)
  }
})

test('Keiko can preserve a companion bonus while paying with another installed source', () => {
  const g = fixture(), poemu = put(g, 'paladin_poemu'), vernissage = put(g, 'urban_art_vernissage')
  delete g.flags.companion
  poemu.counters.credit = 1
  vernissage.counters.credit = 5
  g.runner.credits = 0
  play(g.install(add(g, 'keiko')), d => {
    assert.deepEqual(d.funding?.sources.map(s => s.suggested), [1, 2])
    assert(!d.funding?.sources.some(s => s.rewards || 'forfeitsReward' in s))
    return spend(d, 0)
  })
  assert.deepEqual([poemu.counters.credit, vernissage.counters.credit], [1, 2])
})

test('payment timing reviews flexible splits when requested and leaves forced payments alone', () => {
  for (const setting of ['stop/payment/always', 'windows', 'funding']) {
    const g = fixture(), poemu = put(g, 'paladin_poemu')
    poemu.counters.credit = 2
    g.apply('runner', setting)
    assert(!g.reviewPayments('corp'))
    assert(!g.project('corp').stops?.payment)
    assert.throws(() => g.apply('runner', 'stop/payment/pass'))
    const terms = { purpose: 'install', target: add(g, 'buzzsaw') } as const
    let reviews = 0
    play(g.fund('runner', 4, terms), d => {
      reviews++
      return spend(d, 1)
    })
    assert.equal(reviews, 1)
    g.runner.credits = 3
    play(g.fund('runner', 4, terms), automatic)
    assert.equal(g.runner.credits, 0)
    if (setting === 'windows') g.apply('runner', 'windows')
    g.apply('runner', 'stop/payment/smart')
    assert(!g.reviewPayments('runner'))
  }
})

test('a suggested install payment leaves the last credit on Open Market unless the Runner spends it', () => {
  for (const empty of [false, true]) {
    const g = fixture(), market = put(g, 'open_market')
    market.counters.credit = 5
    const pool = g.runner.credits
    play(g.install(add(g, 'red_team')), d => {
      assert.deepEqual(d.funding?.sources.map(s => s.suggested), [4, 1])
      assert.ok(d.funding?.sources[0].trashOnEmpty)
      return spend(d, empty ? 5 : 4)
    })
    assert.equal(market.zone, empty ? 'discard' : 'installed')
    assert.equal(g.runner.credits, empty ? pool : pool - 1)
  }
})

test('upkeep stays a choice and the suggestion saves only the Stealth that can pay a special cost', () => {
  for (const id of ['penrose', 'unity']) {
    const g = fixture(), taka = put(g, 'trickster_taka'), target = put(g, id)
    taka.counters.credit = 3
    run(g)
    let asked = false
    play(g.fund('runner', 2, { purpose: 'ability', target }), d => {
      asked = true
      assert.deepEqual(d.funding?.sources.map(s => s.suggested), id === 'penrose' ? [1, 1] : [2, 0])
      return spend(d, 1)
    })
    assert.ok(asked)
    assert.equal(taka.counters.credit, 2)
    g.run = undefined
    play(g.emit('turnEnd'), automatic)
    assert.equal(taka.zone, 'installed')
    assert.equal(g.runner.tags, 0)
  }
})
