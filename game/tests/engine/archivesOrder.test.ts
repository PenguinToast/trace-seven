import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, identity, idx, install, live, pass, run } from '../rulings/corpRulingsHelpers.ts'

function archives() {
  const g = fixture(true)
  g.active = 'runner'
  const r = run(g)
  r.server = 'archives'
  return { g, r }
}

test('Installed, rezzed and non-Archives ambushes do not ask for order or payment in the discard pile', () => {
  const { g, r } = archives()
  identity(g, 'bangun_when_disaster_strikes')
  const cards = [
    'cerebral_overwriter', 'urtica_cipher', 'chekist_scion', 'mr_hendrik',
    'angelique_garza_correa', 'ganked', 'behold', 'byte', 'hedge_fund',
  ].map(id => add(g, id, 'discard'))
  // Ganked! still cannot fire, even with rezzed ice protecting Archives.
  live(g, 'palisade', 'archives')
  exercise(g.breach('archives'), d => assert.fail(d.prompt))
  assert.ok(cards.every(c => c.faceup && c.zone === 'discard'))
  assert.equal(r.accessed, cards.length)
  assert.equal(g.flags.accessed, 1)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.corp.credits, 5)
})

test('The only live agenda opens directly. The other cards still count for the run.', () => {
  const { g, r } = archives()
  const agenda = add(g, 'offworld_office', 'discard')
  add(g, 'cerebral_overwriter', 'discard')
  add(g, 'hedge_fund', 'discard')
  let prompts = 0
  exercise(g.breach('archives'), d => {
    prompts++
    assert.equal(d.focus, agenda)
    assert.deepEqual(d.options.map(o => o.access), ['steal'])
    assert.match(d.pickHint!, /2 other cards/)
    assert.equal(g.project('runner').accessing?.total, 1)
    return 0
  })
  assert.equal(prompts, 1)
  assert.equal(g.runner.points, 2)
  assert.equal(r.accessed, 3)
})

test('A real access can change the steal price calculation. Recompute the picker after each one.', () => {
  for (const stealFirst of [true, false]) {
    const { g, r } = archives()
    g.runner.credits = 5
    const bellona = add(g, 'bellona', 'discard')
    const esca = add(g, 'esca', 'discard')
    const nightmare = add(g, 'nightmare_archive', 'discard')
    add(g, 'urtica_cipher', 'discard')
    const menus: string[][] = []
    exercise(g.breach('archives'), d => {
      if (d.options[0].pickPurpose === 'access') {
        menus.push(d.options.map(o => o.id!))
        return idx(d, stealFirst && menus.length === 1 ? bellona : esca)
      }
      if (d.focus === nightmare) return d.options.findIndex(o => o.mode === 'score')
      assert.equal(d.focus, bellona)
      return d.options.findIndex(o => o.access === 'steal')
    })
    assert.deepEqual(menus, stealFirst
      ? [[nightmare.id, esca.id, bellona.id], [nightmare.id, esca.id]]
      : [[nightmare.id, esca.id, bellona.id]])
    assert.equal(bellona.zone, stealFirst ? 'scored' : 'discard')
    assert.equal(g.runner.credits, stealFirst ? 0 : 4)
    assert.equal(nightmare.zone, 'scored')
    assert.equal(r.accessed, 4)
  }
})

test('A hidden Archives root stays selectable without giving away its identity', () => {
  const { g, r } = archives()
  const root = install(g, 'manegarm_skunkworks', 'archives')
  const trap = add(g, 'increased_drop_rates', 'discard')
  add(g, 'byte', 'discard')
  g.corp.badPub = 1
  let orders = 0
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access') {
      orders++
      assert.deepEqual(d.options.map(o => o.id), [undefined, trap.id])
      assert.equal(d.options[0].card, root.uid)
      assert.ok(!d.options[0].label.includes(root.card.title))
      return idx(d, trap)
    }
    if (d.focus === trap) return d.options.findIndex(o => o.answer === false)
    return d.options.findIndex(o => o.access === 'leave')
  })
  assert.equal(orders, 1)
  assert.equal(g.corp.badPub, 0)
  assert.equal(root.zone, 'installed')
  assert.equal(r.accessed, 3)
})

test('Hosting choices disappear as soon as the tool is used. Only actual accesses count.', () => {
  for (const id of ['cupellation', 'heliamphora']) {
    const { g, r } = archives()
    const tool = install(g, id)
    const trap = add(g, 'cerebral_overwriter', 'discard')
    add(g, 'hedge_fund', 'discard')
    add(g, 'palisade', 'discard')
    let orders = 0
    exercise(g.breach('archives'), d => {
      if (d.options[0].pickPurpose === 'access') {
        orders++
        assert.equal(d.options.length, 3)
        return idx(d, trap)
      }
      return d.options.findIndex(o => o.accessSource === id || o.answer === true)
    })
    assert.equal(orders, 1)
    assert.deepEqual(g.hosted(tool), [trap])
    assert.equal(r.accessed, id === 'cupellation' ? 3 : 2)
  }
})

test('Empty wallets and empty purges do not create choices. Manual timing can still inspect every access.', () => {
  for (const manual of [false, true]) {
    const { g, r } = archives()
    install(g, 'cupellation')
    g.runner.credits = 0
    g.manualWindows.corp = g.manualWindows.runner = manual
    const purge = add(g, 'mavirus', 'discard')
    add(g, 'hedge_fund', 'discard')
    const prompts: string[] = []
    exercise(g.breach('archives'), d => {
      prompts.push(d.phase)
      if (d.options[0].pickPurpose === 'access') return idx(d, purge)
      if (d.side === 'corp') return d.options.findIndex(o => o.answer === false)
      return pass(d)
    })
    assert.deepEqual(prompts, manual ? ['choice', 'choice', 'access', 'access'] : [])
    assert.equal(r.accessed, 2)
  }
})

test('A purge during Archives access can add a facedown card. It stays hidden until the Runner reads it.', () => {
  const { g, r } = archives()
  install(g, 'heliamphora')
  g.corp.hand.length = 0
  const secret = add(g, 'hedge_fund')
  const purge = add(g, 'mavirus', 'discard')
  let read = false
  exercise(g.breach('archives'), d => {
    if (d.side === 'corp') {
      assert.equal(d.focus, purge)
      return d.options.findIndex(o => o.answer === true)
    }
    if (d.phase === 'access') {
      assert.equal(d.focus, secret)
      assert.ok(!secret.faceup)
      read = true
      return 0
    }
    assert.equal(d.focus?.id, 'heliamphora')
    return d.options.findIndex(o => o.answer === false)
  })
  assert.ok(read)
  assert.equal(secret.zone, 'discard')
  assert.ok(!secret.faceup)
  assert.equal(r.accessed, 2)
})

test('Charm Offensive can see a copy before The Basalt Spire takes it out of Archives', () => {
  for (const seeFirst of [true, false]) {
    const g = fixture()
    g.active = 'runner'
    const target = live(g, 'palisade', 'hq')
    const copy = add(g, 'palisade', 'discard')
    const spire = add(g, 'the_basalt_spire', 'discard')
    const event = add(g, 'charm_offensive')
    let order = 0
    exercise(g.play(event), d => {
      if (d.options[0].pickPurpose === 'access') {
        order++
        return idx(d, seeFirst ? copy : spire)
      }
      if (d.phase === 'access') return d.options.findIndex(o => o.access === 'steal')
      if (d.options.some(o => o.answer)) return idx(d, 'Yes')
      if (d.options.some(o => o.card === copy.uid)) return idx(d, copy)
      if (d.options.some(o => o.card === target.uid)) return idx(d, target)
      return pass(d)
    })
    assert.equal(order, 1)
    assert.equal(copy.zone, 'hand')
    assert.equal(target.zone, seeFirst ? 'discard' : 'installed')
  }
})

test('Accessing Mavirus before trashing the root can protect Audrey’s new counter', () => {
  for (const purgeFirst of [true, false]) {
    const { g } = archives()
    const audrey = install(g, 'audrey_v2')
    const root = install(g, 'manegarm_skunkworks', 'archives')
    const purge = add(g, 'mavirus', 'discard')
    let offers = 0
    exercise(g.breach('archives'), d => {
      if (d.options[0].pickPurpose === 'access') return idx(d, purgeFirst ? purge : root)
      if (d.focus === root) return d.options.findIndex(o => o.access === 'trash')
      assert.equal(d.focus, purge)
      offers++
      return d.options.findIndex(o => o.answer)
    })
    assert.equal(root.zone, 'discard')
    assert.equal(offers, purgeFirst ? 0 : 1)
    assert.equal(audrey.counters.virus ?? 0, purgeFirst ? 1 : 0)
  }
})
