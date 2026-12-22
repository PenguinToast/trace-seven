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
        assert.equal(d.options.filter(o => o.cardPick).length, 3)
        return idx(d, trap)
      }
      return d.options.findIndex(o => o.accessSource === id || o.answer === true)
    })
    assert.equal(orders, 1)
    assert.deepEqual(g.hosted(tool), [trap])
    assert.equal(r.accessed, id === 'cupellation' ? 3 : 2)
  }
})

test('Leaving one card keeps hosting open. Skipping Cupellation covers the other faceup discards for this breach alone.', () => {
  const { g, r } = archives()
  const tools = [install(g, 'cupellation'), install(g, 'cupellation')]
  const pile = Array.from({ length: 15 }, () => add(g, 'hedge_fund', 'discard'))
  const money = g.runner.credits
  let orders = 0
  exercise(g.breach('archives'), d => {
    if (d.phase === 'access') {
      assert.equal(d.focus, pile[0])
      assert.equal(d.options.filter(o => o.access === 'ability').length, 2)
      return d.options.findIndex(o => o.access === 'leave')
    }
    assert.equal(d.options.filter(o => o.mode === 'skip-faceup').length, 1)
    return ++orders === 1 ? idx(d, pile[0]) : d.options.findIndex(o => o.mode === 'skip-faceup')
  })
  assert.equal(orders, 2)
  assert.equal(r.accessed, 15)
  assert.equal(g.runner.credits, money)
  assert.ok(pile.every(p => p.faceup && p.zone === 'discard'))
  exercise(g.breach('archives'), d => {
    if (d.phase === 'access') return d.options.findIndex(o => o.accessUid === tools[1].uid)
    return !g.hosted(tools[1]).length ? idx(d, pile[1]) : d.options.findIndex(o => o.mode === 'skip-faceup')
  })
  assert.deepEqual(g.hosted(tools[1]), [pile[1]])
  assert.equal(r.accessed, 30)
  assert.equal(g.runner.credits, money - 1)
})

test('Declining every Heliamphora for one card preserves the steal and offers every copy on the last card', () => {
  const { g, r } = archives()
  const hosts = [install(g, 'heliamphora'), install(g, 'heliamphora'), install(g, 'heliamphora')]
  const agenda = add(g, 'offworld_office', 'discard')
  const last = add(g, 'hedge_fund', 'discard')
  let offers = 0
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access') return idx(d, offers ? last : agenda)
    if (d.phase === 'access') return d.options.findIndex(o => o.access === 'steal')
    const skip = d.options.findIndex(o => o.id === 'heliamphora' && o.mode === 'skip-card')
    assert.deepEqual(d.options.map(o => o.answer ?? o.mode), [true, 'skip-card'])
    assert.equal(d.focus, hosts[0])
    return ++offers === 1 ? skip : d.options.findIndex(o => o.answer)
  })
  assert.equal(offers, 2)
  assert.equal(r.accessed, 1)
  assert.equal(agenda.zone, 'scored')
  assert.deepEqual(g.hosted(hosts[0]), [last])
})

test('Declining Heliamphora on faceup discards suppresses every copy without replacing any accesses', () => {
  const { g, r } = archives()
  const hosts = [install(g, 'heliamphora'), install(g, 'heliamphora')]
  const agenda = add(g, 'offworld_office', 'discard')
  const pile = Array.from({ length: 15 }, () => add(g, 'hedge_fund', 'discard'))
  const decisions: string[] = []
  exercise(g.breach('archives'), d => {
    decisions.push(d.phase)
    if (d.phase === 'access') {
      assert.equal(d.focus, agenda)
      return d.options.findIndex(o => o.access === 'steal')
    }
    const skips = d.options.filter(o => o.mode === 'skip-faceup')
    assert.deepEqual(skips.map(o => o.accessSource), ['heliamphora'])
    return d.options.indexOf(skips[0])
  })
  assert.deepEqual(decisions, ['choice', 'access'])
  assert.equal(r.accessed, 16)
  assert.equal(agenda.zone, 'scored')
  assert.ok(hosts.every(h => h.marks.breach === undefined && !g.hosted(h).length))

  // Next breach either copy can replace an access again. Only the actual
  // accesses count, and the unused copy can still decline the rest.
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access')
      return pile[0].zone === 'discard' ? idx(d, pile[0]) : d.options.findIndex(o => o.mode === 'skip-faceup')
    if (d.focus && hosts.includes(d.focus)) return d.options.findIndex(o => o.answer === true)
    return 0
  })
  assert.equal(r.accessed, 30)
  assert.deepEqual(hosts.flatMap(h => g.hosted(h)), [pile[0]])
})

test('Heliamphora can still replace access to a new faceup discard after declining the original pile', () => {
  const { g, r } = archives()
  const host = install(g, 'heliamphora')
  const ice = live(g, 'lamplighter', 'archives')
  add(g, 'hedge_fund', 'discard')
  add(g, 'offworld_office', 'discard')
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access') return d.options.findIndex(o => o.mode === 'skip-faceup')
    if (d.phase === 'access') return d.options.findIndex(o => o.access === 'steal')
    assert.equal(d.focus, host)
    assert.equal(ice.zone, 'discard')
    return d.options.findIndex(o => o.answer === true)
  })
  assert.deepEqual(g.hosted(host), [ice])
  assert.equal(r.accessed, 2)
})

test('Skipping faceup hosting preserves the root, Mavirus, Heliamphora and a hidden card added during the breach', () => {
  const { g, r } = archives()
  const cup = install(g, 'cupellation')
  const hel = install(g, 'heliamphora')
  const root = install(g, 'manegarm_skunkworks', 'archives')
  const purge = add(g, 'mavirus', 'discard')
  const old = add(g, 'hedge_fund', 'discard')
  const agenda = add(g, 'offworld_office', 'discard')
  g.corp.hand.length = 0
  const fresh = add(g, 'hedge_fund')
  let skipped = false, heliamphoraOffered = false
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access') {
      if (!skipped) {
        skipped = true
        return d.options.findIndex(o => o.mode === 'skip-faceup' && o.accessSource === cup.id)
      }
      if (idx(d, root) >= 0) {
        assert.equal(d.options[idx(d, root)].id, undefined)
        return idx(d, root)
      }
      if (idx(d, purge) >= 0) return idx(d, purge)
      assert.equal(d.options[idx(d, fresh)].id, undefined)
      assert.equal(idx(d, old), -1)
      return idx(d, agenda)
    }
    if (d.focus === hel) {
      heliamphoraOffered = true
      return d.options.findIndex(o => o.answer === false)
    }
    if (d.side === 'corp') {
      assert.equal(d.focus, purge)
      return d.options.findIndex(o => o.answer === true)
    }
    if (d.focus === agenda) {
      assert.deepEqual(d.options.map(o => o.access), ['steal'])
      return 0
    }
    assert.ok(d.options.some(o => o.accessSource === cup.id))
    if (d.focus === root) return d.options.findIndex(o => o.access === 'leave')
    assert.equal(d.focus, fresh)
    assert.ok(!fresh.faceup)
    return d.options.findIndex(o => o.accessSource === cup.id)
  })
  assert.ok(skipped && heliamphoraOffered)
  assert.equal(hel.zone, 'discard')
  assert.equal(agenda.zone, 'scored')
  assert.deepEqual(g.hosted(cup), [fresh])
  assert.equal(r.accessed, 5)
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

test('Manual Archives timing keeps every hosting choice, even with multiple affordable targets', () => {
  const { g, r } = archives()
  install(g, 'cupellation')
  g.manualWindows.runner = true
  for (let i = 0; i < 2; i++) add(g, 'hedge_fund', 'discard')
  let offers = 0
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access') {
      assert.ok(d.options.every(o => o.cardPick))
      return 0
    }
    offers++
    assert.ok(d.options.some(o => o.accessSource === 'cupellation'))
    return d.options.findIndex(o => o.access === 'leave')
  })
  assert.equal(offers, 2)
  assert.equal(r.accessed, 2)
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

test('Smart orders independent Archives effects but still records each Charm Offensive target', () => {
  const g = fixture()
  g.active = 'runner'
  identity(g, 'bangun_when_disaster_strikes')
  install(g, 'cupellation')
  const first = live(g, 'palisade', 'hq')
  const second = live(g, 'tithe', 'rd')
  for (const id of ['palisade', 'tithe', 'mavirus', 'mavirus']) add(g, id, 'discard')
  let orders = 0
  exercise(g.play(add(g, 'charm_offensive')), d => {
    if (d.options[0].pickPurpose === 'access') {
      orders++
      return d.options.findIndex(o => o.accessSource === 'cupellation')
    }
    if (idx(d, first) >= 0 && idx(d, second) >= 0) return idx(d, second)
    return pass(d)
  })
  assert.equal(orders, 1)
  assert.equal(first.zone, 'installed')
  assert.equal(second.zone, 'discard')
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

test('A single Archives decline preserves actual steals, other titles and the next breach', () => {
  const { g, r } = archives()
  const devices = [install(g, 'archives_interface'), install(g, 'archives_interface')]
  const film = install(g, 'film_critic')
  const pile = Array.from({ length: 15 }, () => add(g, 'hedge_fund', 'discard'))
  const agendas = [add(g, 'offworld_office', 'discard'), add(g, 'offworld_office', 'discard')]
  const skipped: string[] = []
  exercise(g.breach('archives'), d => {
    const skips = d.options.filter(o => o.mode === 'skip-faceup')
    if (skips.length) {
      if (!skipped.length) assert.deepEqual(skips.map(o => o.accessSource).sort(), ['archives_interface', 'film_critic'])
      skipped.push(skips[0].accessSource!)
      return d.options.indexOf(skips[0])
    }
    assert.ok(!d.focus || ![film, ...devices].includes(d.focus))
    return d.phase === 'access' ? d.options.findIndex(o => o.access === 'steal') : 0
  })
  assert.equal(skipped.length, 2)
  assert.equal(r.accessed, 17)
  assert.ok(agendas.every(p => p.zone === 'scored'))
  assert.equal(g.runner.points, 4)
  assert.ok(devices.every(p => !p.marks.breach))
  assert.deepEqual(g.hosted(film), [])
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access')
      return pile[0].zone === 'discard' ? idx(d, pile[0]) : d.options.findIndex(o => o.mode === 'skip-faceup')
    return 0
  })
  assert.equal(pile[0].marks.removed, 1)
  assert.equal(pile.filter(p => p.zone === 'discard').length, 14)
  assert.equal(r.accessed, 31)
})

test('Immolation can pass on faceup targets without trashing the installed ice', () => {
  const g = fixture(true)
  g.active = 'runner'
  const wall = live(g, 'ice_wall', 'hq')
  const copies = [add(g, 'ice_wall', 'discard'), add(g, 'ice_wall', 'discard')]
  const event = add(g, 'immolation_script')
  let shortcuts = 0
  exercise(g.play(event), d => {
    const skip = d.options.findIndex(o => o.mode === 'skip-faceup' && o.accessSource === event.id)
    if (skip >= 0) { shortcuts++; return skip }
    assert.ok(!d.options.some(o => o.card === wall.uid && o.kind === 'select'))
    return pass(d)
  })
  assert.equal(shortcuts, 1)
  assert.equal(wall.zone, 'installed')
  assert.ok(copies.every(p => p.zone === 'discard'))
  assert.equal(event.zone, 'discard')
})

test('Older Archives orders keep their original offers and manual play keeps individual answers', () => {
  for (const manual of [false, true]) {
    const { g, r } = archives()
    if (manual) g.manualWindows.runner = true
    else Object.assign(g, { cardPoolVersion: 5 })
    const tool = install(g, 'archives_interface')
    for (let n = 0; n < 3; n++) add(g, 'hedge_fund', 'discard')
    let offers = 0
    exercise(g.breach('archives'), d => {
      assert.ok(!d.options.some(o => o.mode === 'skip-faceup'))
      if (d.focus === tool) {
        offers++
        return d.options.findIndex(o => o.answer === false)
      }
      return 0
    })
    assert.equal(offers, 3)
    assert.equal(r.accessed, 3)
  }
})

test('Passing both Archives Interfaces for one card keeps both removals available for later cards', () => {
  const { g, r } = archives()
  const devices = [install(g, 'archives_interface'), install(g, 'archives_interface')]
  const agenda = add(g, 'offworld_office', 'discard')
  const junk = [add(g, 'hedge_fund', 'discard'), add(g, 'ice_wall', 'discard')]
  let declines = 0
  exercise(g.breach('archives'), d => {
    if (d.options[0].pickPurpose === 'access') return agenda.zone === 'discard' ? idx(d, agenda) : 0
    if (d.phase === 'access') return d.options.findIndex(o => o.access === 'steal' || o.access === 'leave')
    if (d.focus && devices.includes(d.focus)) {
      if (agenda.zone === 'discard') {
        declines++
        return d.options.findIndex(o => o.mode === 'skip-card')
      }
      return d.options.findIndex(o => o.answer === true)
    }
    return 0
  })
  assert.equal(declines, 1)
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.runner.points, 2)
  assert.equal(r.accessed, 1)
  assert.ok(junk.every(p => p.marks.removed))
  assert.ok(devices.every(p => p.marks.breach))
})
