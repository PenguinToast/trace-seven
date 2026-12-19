import test from 'node:test'
import assert from 'node:assert/strict'
import { add, dynamic, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

test('Skipping one bypass title preserves other reactions and all copies at the next ice', () => {
  const g = fixture()
  const inner = rez(g, 'palisade'), chisel = put(g, 'chisel'), outer = rez(g, 'palisade')
  const mal = [put(g, 'malandragem'), put(g, 'malandragem')]
  const back = [put(g, 'backstitching'), put(g, 'backstitching')]
  g.flags['mark:hq'] = 1
  const offers: string[][] = []
  play(g.makeRun('hq'), d => {
    if (d.options[0].trigger) {
      const skips = d.options.filter(o => o.mode === 'skip-encounter')
      offers.push(skips.map(o => o.id!))
      if (g.run!.ice === outer) {
        return d.options.indexOf(skips.find(o => o.id === back[0].id)!)
      }
      assert.equal(g.run!.ice, inner)
      if (skips.length) return d.options.indexOf(skips[0])
      return d.options.findIndex(o => o.card === chisel.uid)
    }
    if (mal.includes(d.focus!)) {
      if (g.run!.ice === outer && d.focus === mal[0]) {
        assert.ok(d.options.some(o => o.mode === 'skip-encounter'))
        return 0
      }
      return 1
    }
    assert.ok(!back.includes(d.focus!))
    return next(d)
  })
  assert.deepEqual(offers, [['malandragem', 'backstitching'], ['backstitching'], []])
  assert.equal(chisel.counters.virus, 1)
  assert.ok(back.every(p => p.zone === 'installed'))
  assert.deepEqual(mal.map(p => p.counters.power), [1, 1])
  assert.ok(g.flags.success)
})

test('Smart offers one decision while Manual can decline and use a later bypass copy', () => {
  for (const manual of [true, false]) {
    const g = fixture()
    rez(g, 'palisade')
    const copies = [put(g, 'malandragem'), put(g, 'malandragem'), put(g, 'malandragem')]
    g.manualWindows.runner = manual
    const orders: number[] = []
    let answers = 0
    play(g.makeRun('hq'), d => {
      if (d.options[0].trigger) {
        orders.push(d.options.filter(o => o.mode === 'skip-encounter').length)
        return 0
      }
      if (d.focus?.id === 'malandragem') {
        assert.deepEqual(d.options.map(o => o.mode), manual ? ['decline', 'spend'] : ['spend', 'skip-encounter'])
        return ++answers === 3 ? 1 : 0
      }
      return next(d)
    })
    assert.deepEqual(orders, manual ? [0, 0] : [])
    assert.equal(answers, manual ? 3 : 1)
    assert.deepEqual(copies.map(p => p.counters.power), manual ? [2, 2, 1] : [1, 2, 2])
    assert.ok(g.flags.success)
  }
})

test('An interchangeable Threat 4 bypass keeps both costs and applies only the chosen one', () => {
  for (const mode of ['spend', 'remove', 'skip-encounter']) {
    const g = fixture()
    rez(g, 'palisade')
    const first = put(g, 'malandragem'), second = put(g, 'malandragem')
    for (let i = 0; i < 2; i++) g.move(add(g, 'offworld_office'), 'scored', 'runner')
    play(g.makeRun('hq'), d => {
      if (d.focus !== first) return next(d)
      assert.deepEqual(d.options.map(o => o.mode), ['spend', 'remove', 'skip-encounter'])
      return d.options.findIndex(o => o.mode === mode)
    })
    assert.equal(!!g.flags.success, mode !== 'skip-encounter')
    if (mode === 'remove') assert.ok(!g.rig.includes(first))
    else assert.equal(first.counters.power, mode === 'spend' ? 1 : 2)
    assert.equal(second.counters.power, 2)
  }
})

test('Palisade only offers usable bypasses, including the separate Threat 4 cost', () => {
  for (const scenario of ['short counters', 'too strong', 'already spent', 'threat']) {
    const g = fixture()
    const ice = rez(g, 'palisade', scenario === 'too strong' || scenario === 'threat' ? 'new' : 'hq')
    const cur = put(g, 'curupira'), mal = put(g, 'malandragem')
    cur.counters.power = scenario === 'short counters' ? 2 : 3
    if (scenario === 'already spent' || scenario === 'threat') mal.marks.used = g.serial
    if (scenario === 'threat') {
      g.move(add(g, 'offworld_office'), 'scored', 'runner')
      g.move(add(g, 'offworld_office'), 'scored', 'runner')
    }
    const orders: string[][] = []
    play(g.makeRun(ice.server!), d => {
      if (d.options[0].trigger) {
        orders.push(d.options.map(o => o.id!))
        return d.options.findIndex(o => o.card === mal.uid)
      }
      if (d.focus === mal) return 1
      return next(d)
    })
    assert.deepEqual(orders, scenario === 'threat' ? [[cur.id, mal.id]] : [], scenario)
    assert.equal(cur.counters.power, scenario === 'short counters' ? 2 : scenario === 'threat' ? 3 : 0)
    if (scenario === 'threat') assert.ok(!g.rig.includes(mal))
    else assert.equal(mal.counters.power, scenario === 'short counters' ? 1 : 2)
    assert.ok(g.flags.success)
  }
})

test('Chisel brings Malandragem into the encounter order only after reducing Palisade to 3', () => {
  const g = fixture(), ice = rez(g, 'palisade', 'new')
  const cur = put(g, 'curupira'), mal = put(g, 'malandragem'), chisel = put(g, 'chisel')
  cur.counters.power = 3
  const orders: string[][] = []
  play(g.makeRun(ice.server!), d => {
    if (d.options[0].trigger) {
      orders.push(d.options.map(o => o.id!))
      return d.options.findIndex(o => o.card === (orders.length === 1 ? chisel : mal).uid)
    }
    return d.focus === mal ? 1 : next(d)
  })
  assert.deepEqual(orders, [[cur.id, chisel.id], [cur.id, mal.id]])
  assert.equal(g.strength(ice), 3)
  assert.equal(mal.counters.power, 1)
  assert.equal(cur.counters.power, 3)
  assert.ok(g.flags.success)
})

test('Trashing the ice with Chisel cancels both the other bypass and the encounter paid window', () => {
  const g = fixture(), ice = rez(g, 'palisade')
  const chisel = put(g, 'chisel'), mal = put(g, 'malandragem')
  chisel.counters.virus = 2
  g.apply('runner', 'stop/encounter-ice/always')
  play(g.makeRun('hq'), d => {
    if (d.options[0].trigger) return d.options.findIndex(o => o.card === chisel.uid)
    assert.notEqual(d.focus, mal)
    assert.notEqual(d.phase, 'encounter-ice')
    return next(d)
  })
  assert.equal(ice.zone, 'discard')
  assert.equal(mal.counters.power, 2)
  assert.ok(g.flags.success)
})

test('Physarum Entangler competes for a bypass only on affordable, non-barrier hosts', () => {
  for (const [id, credits, available] of [['palisade', 3, false], ['whitespace', 1, false], ['whitespace', 2, true]] as const) {
    const g = fixture()
    const ice = rez(g, id)
    const mal = put(g, 'malandragem'), physarum = put(g, 'physarum_entangler')
    g.runner.credits = credits
    let orders = 0
    play(g.makeRun('hq'), d => {
      if (d.options[0].trigger) {
        orders++
        return d.options.findIndex(o => o.card === physarum.uid)
      }
      return d.focus === mal ? 1 : next(d)
    })
    assert.equal(orders, Number(available))
    assert.equal(g.runner.credits, available ? 0 : credits)
    assert.equal(mal.counters.power, available ? 2 : 1)
    const source = available ? 'Physarum Entangler · 2 credits' : 'Malandragem · 1 power counter'
    assert.deepEqual(g.project('corp').log.filter(line => line.startsWith('Bypassed ')),
      ['Bypassed ' + ice.card.title + ' · ' + source])
    assert.ok(g.flags.success)
  }
})

test('Stick and Poke adds a subroutine and takes Physarum out of the remaining order', () => {
  const g = fixture()
  rez(g, 'whitespace')
  const physarum = put(g, 'physarum_entangler'), mal = put(g, 'malandragem'), stick = put(g, 'stick_and_poke')
  g.runner.credits = 2
  const orders: string[][] = []
  play(g.makeRun('hq'), d => {
    if (d.options[0].trigger) {
      orders.push(d.options.map(o => o.id!))
      return d.options.findIndex(o => o.card === stick.uid)
    }
    return d.focus === mal ? 1 : next(d)
  })
  assert.deepEqual(orders, [[physarum.id, mal.id, stick.id]])
  assert.equal(g.runner.credits, 2)
  assert.equal(mal.counters.power, 1)
  assert.ok(g.flags.success)
})

test('An earlier bypass cannot defer S-Dobrado or Alarm Clock’s first encounter to the next ice', () => {
  for (const id of ['s_dobrado', 'alarm_clock']) {
    const g = fixture()
    rez(g, 'palisade')
    const outer = rez(g, 'palisade'), mal = put(g, 'malandragem')
    if (id === 'alarm_clock') put(g, id)
    let orders = 0
    play(id === 'alarm_clock' ? g.emit('turnStart') : g.play(add(g, id)), d => {
      if (d.options[0].trigger) {
        orders++
        assert.equal(g.run!.ice, outer)
        return d.options.findIndex(o => o.card === mal.uid)
      }
      return d.focus === mal ? 1 : next(d)
    })
    assert.equal(orders, 1)
    assert.equal(mal.counters.power, 1)
    assert.equal(g.flags.encounters, 2)
    assert.ok(!g.flags.success)
  }
})

test('Flux Capacitor waits for Curupira’s first counter and unrelated copies of Lethe stay quiet', () => {
  const g = fixture()
  rez(g, 'palisade')
  const cur = put(g, 'curupira')
  put(g, 'flux_capacitor')
  rez(g, 'lethe', 'rd')
  rez(g, 'lethe', 'archives')
  play(g.makeRun('hq'), d => {
    assert.ok(!d.options[0].trigger)
    return dynamic(d)
  })
  assert.equal(cur.counters.power, 2)
  assert.equal(g.runner.tags, 0)
  assert.ok(g.flags.success)
})

test('Always Have a Backup Plan only competes with Malandragem when the retry reaches the recorded ice', () => {
  const g = fixture()
  rez(g, 'palisade')
  const mal = put(g, 'malandragem'), event = add(g, 'always_have_a_backup_plan')
  const orders: number[] = []
  play(g.play(event), d => {
    if (d.options[0].trigger) {
      orders.push(g.flags.runs)
      return d.options.findIndex(o => o.card === event.uid)
    }
    return next(d) // Decline Malandragem on the first run, accept the retry.
  })
  assert.deepEqual(orders, [2])
  assert.equal(mal.counters.power, 2)
  assert.ok(g.flags.success)
})

test('The Twinning can spend a counter earned from paying for Cupellation during the same HQ breach', () => {
  const g = fixture(), twin = put(g, 'the_twinning'), cup = put(g, 'cupellation')
  g.host(cup, add(g, 'hedge_fund'))
  const credits = put(g, 'methuselah')
  credits.counters.credit = 1
  g.runner.credits = 0
  for (let i = 0; i < 4; i++) add(g, 'hedge_fund')
  let accesses = 0
  play(g.makeRun('hq'), d => {
    assert.ok(!d.options[0].trigger)
    if (d.focus === twin) return d.options.findIndex(o => o.mode === 1)
    if (d.phase === 'access') accesses++
    return next(d)
  })
  assert.equal(cup.zone, 'discard')
  assert.equal(credits.counters.credit, 0)
  assert.equal(twin.counters.power, 0)
  assert.equal(accesses, 4)
  for (const seat of ['corp', 'runner'] as const)
    assert.deepEqual(g.project(seat).log.filter(line => line.includes('extra HQ access')), [
      'Runner pays 1 credit for 2 extra HQ accesses · Cupellation',
      'Runner spends 1 power counter for 1 extra HQ access · The Twinning',
    ])
})

test('Repeated optional abilities can pass together without spending the copies on future encounters', () => {
  for (const [id, ice, heap] of [
    ['paperclip', 'ice_wall', true], ['black_orchestra', 'enigma', true], ['mkultra', 'neural_katana', true],
    ['panchatantra', 'ice_wall', false], ['laamb', 'enigma', false], ['engolo', 'ice_wall', false],
    ['femme_fatale', 'ice_wall', false],
  ] as const) {
    const g = fixture()
    for (let i = 0; i < 8; i++) add(g, 'sure_gamble')
    const wall = rez(g, ice)
    const copies = Array.from({ length: 2 }, () => heap ? add(g, id, 'discard') : put(g, id))
    if (id === 'femme_fatale') for (const p of copies) p.marks[wall.uid] = wall.marks['femme:' + p.uid] = 1
    const money = g.runner.credits
    for (let n = 0; n < 2; n++) {
      let skips = 0
      play(g.makeRun('hq'), d => {
        const skip = d.options.findIndex(o => o.mode === 'skip-encounter' && o.id === id)
        if (skip >= 0) { skips++; return skip }
        return next(d)
      })
      assert.equal(skips, 1, id)
      assert.ok(copies.every(p => p.zone === (heap ? 'discard' : 'installed') && !p.marks.used && !p.marks.painted))
      assert.equal(g.runner.credits, money)
    }
  }
})
