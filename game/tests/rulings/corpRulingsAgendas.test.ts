import test from 'node:test'
import assert from 'node:assert/strict'
import {
  fixture,
  add,
  exercise,
  install,
  run,
  identity,
  live,
  idx,
  pick,
  pass,
  use,
  step,
  start,
  agenda,
  scored,
  standIn,
} from './corpRulingsHelpers.ts'
import { registry } from '../../registry.ts'
import { english } from '../../engine/messages.ts'
test('NRDB 383 1107 · Architect preserves unchosen order and reacts to installation before rezzing (fixture)', (t) => {
  const g = fixture(),
    p = agenda(g, 'architect_deployment_test'),
    q = add(g, 'nico_campaign', 'deck')
  let triggered = false
  standIn(t, g.runner.identity, {
    on: {
      install: function* (g, p, t) {
        assert.equal(t, q)
        assert.ok(!q.rezzed)
        triggered = true
      },
    },
  })
  const order = g.corp.deck.slice(1)
  exercise(g.score(p), (d) => pick(d, q, /new/i))
  assert.deepEqual(g.corp.deck, order)
  assert.ok(triggered && q.rezzed)
})
test('NRDB 387 · Yagi swaps an installed position, preserves the approach and offers an immediate jack out', () => {
  for (const phase of ['approach-ice', 'encounter-ice'] as const) {
    const g = fixture(),
      y = scored(g, 'project_yagi_uda', 1),
      a = live(g, 'palisade', 'rd'),
      b = add(g, 'tithe')
    const slot = a.uid
    const r = run(g)
    r.phase = phase
    r.ice = a
    let jack = false
    use(g, y, (d) => {
      if (d.options.some(o => o.card === a.uid))
        assert.deepEqual(
          d.options.map((o) => o.card),
          [a.uid],
        )
      if (d.prompt?.includes('Jack out')) jack = true
      return pick(d, a, b, 'No')
    })
    assert.ok(jack && !a.rezzed && !b.rezzed)
    const returned = g.project('runner').events!.find(e => e.kind === 'return')
    assert.equal(returned?.uid, slot)
    assert.equal(returned?.id, 'palisade')
    assert.equal(returned?.destination, 'hand')
    assert.equal(returned?.handUid, undefined)
    assert.ok(returned?.offset)
    assert.equal(r.ice, phase === 'approach-ice' ? b : a)
    assert.equal(g.servers.find((s) => s.id === 'rd')!.ice[0], b)
  }
})
test('NRDB 388 · Sting counts only copies scored by the opposite player', () => {
  for (const scoredBy of ['corp', 'runner'] as const)
    for (const n of [0, 1, 2]) {
      const g = fixture()
      for (let i = 0; i < 2; i++)
        g.move(add(g, 'sting'), 'scored', i < n ? (scoredBy === 'corp' ? 'runner' : 'corp') : scoredBy)
      const q = agenda(g, 'sting')
      exercise(scoredBy === 'corp' ? g.score(q) : g.access(q))
      assert.equal(g.runner.hand.length, 4 - n)
    }
})
test('NRDB 395 948 · game-winning theft wins before Divested Trust or Fujii damage (fixture)', () => {
  const g = fixture()
  scored(g, 'divested_trust')
  g.runner.extraPoints = g.goal - 2
  for (const p of g.runner.hand.slice()) g.move(p, 'deck')
  assert.throws(() => exercise(g.access(add(g, 'fujii_asset_retrieval'))))
  assert.equal(g.winner, 'runner')
  assert.equal(g.corp.scored.length, 1)
})
test('NRDB 395 · Divested Trust resolves before choosing the next access and re-theft is a fresh event (fixture)', () => {
  const g = fixture()
  scored(g, 'divested_trust')
  const p = add(g, 'send_a_message', 'discard'),
    q = add(g, 'greenmail', 'discard')
  exercise(g.breach('archives'), (d) => pick(d, p.card.title, 'Yes'))
  assert.equal(p.zone, 'hand')
  assert.ok(g.project('runner').log.includes('Divested Trust · Send a Message returned to HQ'))
  assert.equal(q.zone, 'scored')
  assert.equal(g.flags.steal, 2)
  exercise(g.access(p))
  assert.equal(g.flags.steal, 3)
  assert.equal(g.flags.stolenPoints - (q.card.points ?? 0), 6)
})
test('NRDB 431 · Flower Sermon reveals before draw modifiers, then returns a card even if drawn cards were diverted (fixture)', (t) => {
  const g = fixture(),
    s = scored(g, 'flower_sermon', 5)
  g.serial = 1
  const top = g.corp.deck.slice(0, 3),
    back = g.corp.hand[0]
  standIn(t, g.corp.identity, {
    on: {
      beforeDraw: function* (h) {
        assert.equal(g.flags.drawing, 2)
        assert.ok(g.project('runner').log.includes('corp reveals ' + top[0].card.title))
        h.corp.deck.push(h.corp.deck.splice(1, 1)[0])
      },
      draw: function* (h) {
        assert.ok(h.corp.hand.includes(top[0]) && h.corp.hand.includes(top[2]))
        h.move(top[0], 'other')
        h.move(top[2], 'other')
      },
    },
  })
  use(g, s, (d) => idx(d, back))
  assert.equal(g.corp.deck[0], back)
  assert.equal(g.corp.deck.at(-1), top[1])
})
test('NRDB 439 · paying Bellona on a run triggers GameNET', () => {
  const g = fixture()
  run(g)
  identity(g, 'gamenet_where_dreams_are_real')
  exercise(g.access(add(g, 'bellona')))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, 6)
})
test('NRDB 514 · Longevity Serum finishes before the opposing score-triggered mill (fixture)', (t) => {
  const g = fixture(),
    p = agenda(g, 'longevity_serum')
  standIn(t, g.runner.identity, {
    on: {
      score: function* (g) {
        yield* g.trash(g.corp.deck[0])
      },
    },
  })
  exercise(g.score(p), pass)
  assert.equal(g.corp.discard.length, 1)
})
test('NRDB 548 · Send a Message also ignores non-credit rez costs (fixture)', () => {
  const g = fixture(),
    a = install(g, 'piranhas', 'rd')
  install(g, 'fransofia_ward')
  assert.equal(g.mod('rezCost', a), 1)
  exercise(g.score(agenda(g, 'send_a_message')), (d) => idx(d, a))
  assert.ok(a.rezzed)
  assert.ok(g.project('corp').log.includes('Corp rezzes Piranhas for 0 credits · Send a Message'))
  const price = g.project('runner').boardReceipts?.findLast(r => r.kind === 'price')
  assert.deepEqual(price?.parts.map(p => [english(p.label), p.amount]), [['Send a Message', -5]])
  assert.equal(price?.extra, undefined)
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.corp.credits, 5)
})
test('NRDB 671 · Midnight-3 skips an overfull discard', () => {
  const g = fixture(),
    p = agenda(g, 'midnight_3_arcology')
  start(g)
  step(g, 'score', p)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  assert.equal(g.active, 'runner')
  assert.ok(g.corp.hand.length > g.handSize('corp'))
})
test('NRDB 680 681 · Blood in the Water exposes the current grip size for lookup before and after theft (fixture)', () => {
  const g = fixture(),
    p = add(g, 'blood_in_the_water', 'deck')
  exercise(g.access(p), () => {
    assert.equal(g.advancement(p), 5)
    return 0
  })
  exercise(g.draw('runner', 1))
  assert.equal(g.advancement(p), 6)
})
test('NRDB 682 683 · Regenesis sees an operation entering Archives but not Moon Pool removal', () => {
  for (const useOp of [true, false]) {
    const g = fixture(),
      p = agenda(g, 'regenesis'),
      bonus = add(g, 'greenmail', 'discard')
    g.serial = 1
    if (useOp) exercise(g.play(add(g, 'seamless_launch')), (d) => idx(d, p))
    else use(g, live(g, 'moon_pool'))
    exercise(g.score(p))
    assert.equal(bonus.zone, useOp ? 'discard' : 'scored')
  }
})
test('NRDB 704 714 720 721 · paying Azef allows Ob to install Malapert for the score, or overwrite Azef and abort', () => {
  for (const overwrite of [true, false]) {
    const g = fixture()
    identity(g, 'ob_superheavy_logistics_extract_export_excel')
    const p = agenda(g, 'azef_protocol'),
      t = live(g, overwrite ? 'bass_ch1r180g4' : 'nico_campaign')
    const q = add(g, overwrite ? 'nico_campaign' : 'malapert_data_vault', 'deck')
    let search = false
    exercise(g.score(p), (d) => {
      if (d.prompt?.includes('non-agenda')) {
        search = true
        return 1
      }
      return pick(d, t, q, 'Server 1', 'Yes', 'Decline')
    })
    assert.ok(q.rezzed)
    assert.equal(q.server, p.server)
    assert.equal(p.zone, overwrite ? 'discard' : 'scored')
    if (overwrite) {
      // Neither the failed scoring cost nor the installation publishes Azef.
      const { log } = g.project('runner')
      assert.ok(log.includes('Trashed ' + t.card.title))
      assert.ok(log.includes('Trashed a facedown card'))
      assert.ok(log.every(line => !line.includes(p.card.title)))
    }
    assert.equal(search, !overwrite)
  }
})
test('NRDB 722 · losing a discount while paying Azef cannot score an underadvanced agenda (fixture)', (t) => {
  const g = fixture(),
    p = agenda(g, 'azef_protocol'),
    grid = live(g, 'malapert_data_vault', p.server)
  standIn(t, grid, { mod: { advancement: () => -1 } })
  p.counters.advancement = g.advancement(p)
  exercise(g.score(p))
  assert.equal(p.zone, 'installed')
})
test('NRDB 793 794 935 · Hybrid pays install after optional trash and Hermes returns the new unrezzed card', () => {
  for (const overwrite of [true, false]) {
    const g = fixture(),
      p = agenda(g, 'hybrid_release'),
      q = add(g, 'palisade', 'discard'),
      old = install(g, 'tithe', 'rd')
    install(g, 'hermes')
    let returned = false
    exercise(g.score(p), (d) => {
      if (d.side === 'runner') {
        assert.ok(!q.rezzed && q.zone === 'installed')
        returned = true
        return idx(d, q)
      }
      return pick(d, q, 'R&D', overwrite ? old : 'Decline')
    })
    assert.ok(returned)
    assert.equal(q.zone, 'hand')
    assert.equal(g.corp.credits, overwrite ? 5 : 4)
    assert.equal(old.zone, overwrite ? 'discard' : 'installed')
  }
})
test('NRDB 875 876 877 · Stegodon stacks and affects breakers installed after another source derezzed ice', () => {
  const g = fixture()
  scored(g, 'stegodon_mk_iv')
  scored(g, 'stegodon_mk_iv')
  const ice = live(g, 'tithe', 'rd')
  run(g)
  ice.rezzed = false
  exercise(g.emit('derez', ice))
  const breaker = install(g, 'cleaver')
  assert.equal(g.strength(breaker), breaker.card.strength! - 4)
})
test('NRDB 893 894 · Slash and Burn expends only from HQ and enters Archives faceup', () => {
  const g = fixture(),
    p = add(g, 'slash_and_burn_agriculture'),
    past = scored(g, p.id)
  start(g)
  assert.ok(!g.project('corp').actions.some((a) => a.card === past.uid))
  step(g, 'expend', p)
  assert.ok(p.faceup && p.zone === 'discard')
})
test('NRDB 909 1133 · neither stolen activated ability is usable by the Runner', () => {
  for (const id of ['oracle_thinktank', 'next_big_thing']) {
    const g = fixture(),
      p = add(g, id)
    exercise(g.access(p))
    g.corp.clicks = g.runner.clicks = 1
    const fn = registry[id].abilities!
    assert.equal(fn(g, p, 'runner', 'action').length, 0)
    assert.equal(fn(g, p, 'corp', 'action').length, 1)
  }
})
test('NRDB 1032 · Kingmaking permits zero draws', () => {
  const g = fixture(),
    p = agenda(g, 'kingmaking'),
    n = g.corp.deck.length
  exercise(g.score(p), (d) => pick(d, '0', 'Decline'))
  assert.equal(g.corp.deck.length, n)
})
test('NRDB 1033 · Stoke installed while set aside is not installed from HQ (fixture)', () => {
  const g = fixture(),
    p = add(g, 'stoke_the_embers', 'deck')
  g.move(p, 'other')
  exercise(g.install(p, 'new'))
  assert.equal(g.corp.credits, 7)
  assert.equal(p.counters.advancement, 1)
  assert.deepEqual(g.project('runner').servers.find(s => s.id === p.server)!.root[0],
    { uid: p.uid, seenId: p.id, counters: { advancement: 1 } })
})
test('NRDB 1041 1044 · Eminent Domain splits five credits across install and Logjam rez', () => {
  const g = fixture()
  install(g, 'palisade', 'rd')
  const p = add(g, 'eminent_domain')
  const ice = add(g, 'logjam')
  g.corp.clicks = 1
  const action = registry[p.id].handAbilities!(g, p, 'corp', 'action')[0]
  exercise(g.controlled('corp', action.exec!, p, 'expend'), (d) =>
    pick(d, ice, 'R&D', 'Decline'),
  )
  assert.ok(ice.rezzed)
  assert.equal(g.corp.credits, 2)
  assert.equal(ice.counters.advancement, 2)
  const view = g.project('runner')
  assert.ok(view.log.includes('Corp rezzes Logjam for 2 credits · Eminent Domain'))
  assert.deepEqual(view.boardReceipts?.filter(r => r.kind === 'price').map(r =>
    [r.base, r.paid, r.parts.map(p => [english(p.label), p.amount])]), [
    [1, 0, [['Eminent Domain', -1]]],
    [6, 2, [['Eminent Domain', -4]]],
  ])
})
test('NRDB 1045 · Basalt Spire can reclaim the card just milled', () => {
  const g = fixture(),
    p = scored(g, 'the_basalt_spire', 2),
    t = g.corp.deck[0]
  use(g, p, (d) => idx(d, t))
  assert.equal(t.zone, 'hand')
})
test('NRDB 1054 1055 · simultaneous Lightning rezzes give both Echoes two power and derez as many as possible', () => {
  const g = fixture()
  const lab = agenda(g, 'lightning_laboratory')
  exercise(g.score(lab))
  assert.equal(lab.counters.agenda, 1)
  const a = install(g, 'echo', 'rd')
  const b = install(g, 'echo', 'rd')
  g.active = 'runner'
  run(g)
  exercise(g.emit('runStart'))
  assert.equal(lab.counters.agenda, 0)
  assert.ok(g.project('runner').corp.scored[0].scoreEffect, 'Derez is pending until turn end')
  assert.equal(a.counters.power, 2)
  assert.equal(b.counters.power, 2)
  assert.equal(g.project('runner').log.filter(s => s === 'Corp rezzes Echo for 0 credits · Lightning Laboratory').length, 2)
  exercise(g.trash(a))
  exercise(g.emit('turnEnd'))
  assert.ok(!b.rezzed)
  assert.ok(g.project('runner').log.includes('Corp derezzes Echo · Lightning Laboratory'))
  assert.ok(!g.project('runner').corp.scored[0].scoreEffect)
})
test('NRDB 1066 1070 1071 · forced encounters bypass independently and do not pass ice again (Kyuban fixture)', (t) => {
  const g = fixture()
  const a = scored(g, 'sisyphus_protocol')
  scored(g, a.id)
  live(g, 'tithe', 'rd')
  install(g, 'physarum_entangler')
  g.active = 'runner'
  g.runner.credits = 10
  let passes = 0
  standIn(t, g.runner.identity, {
    on: {
      passIce: function* (g) {
        passes++
        g.gain('runner', 2)
      },
    },
  })
  exercise(g.makeRun('rd'), (d) => pick(d, 'Pay 1 credit', 'Yes', 'Jack out', 'Pass priority'))
  assert.equal(g.flags.encounters, 3)
  assert.equal(passes, 1)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(g.runner.credits, 6)
})
test('NRDB 1067 1069 · Sisyphus follows swapped ice but cannot react to destroyed ice (fixture)', (t) => {
  const g = fixture(),
    p = scored(g, 'sisyphus_protocol'),
    a = live(g, 'tithe', 'rd'),
    b = install(g, 'palisade', 'hq')
  g.active = 'runner'
  standIn(t, g.runner.identity, {
    on: {
      passIce: function* (g) {
        const s = g.servers.find((s) => s.id === 'rd')!,
          d = g.servers.find((s) => s.id === 'hq')!
        s.ice[0] = b
        d.ice[0] = a
        a.server = 'hq'
        b.server = 'rd'
      },
    },
  })
  exercise(g.makeRun('rd'), (d) => pick(d, 'Pay 1 credit', 'Jack out', 'Pass priority'))
  assert.equal(g.flags.encounters, 2)
  assert.equal(g.runner.hand.length, 3)
  registry[g.runner.identity.id] = {
    on: {
      encounter: function* (g, p, t) {
        yield* g.trash(t!)
      },
    },
  }
  g.serial++
  exercise(g.makeRun('hq'), pass)
  assert.notEqual(p.marks.used, g.serial)
  assert.equal(a.zone, 'discard')
})
test('NRDB 1068 1353 · Capybara stops an already-pending encounter while Knowledge Seeker never triggers one', () => {
  for (const cap of [true, false]) {
    const g = fixture()
    scored(g, 'sisyphus_protocol')
    const ice = live(g, cap ? 'tithe' : 'knowledge_seeker', 'rd')
    if (cap) {
      install(g, 'physarum_entangler')
      install(g, 'capybara')
    } else ice.counters.virus = 3
    g.active = 'runner'
    let prompted = false
    exercise(g.makeRun('rd'), (d) => {
      if (d.prompt?.includes('again?')) prompted = true
      return pick(d, 'Pay 1 credit', 'Yes', 'Jack out', 'Pass priority')
    })
    assert.equal(prompted, cap)
    assert.equal(g.flags.encounters, 1)
    assert.ok(!ice.rezzed)
    if (cap) assert.equal(g.corp.credits, 4)
  }
})
test('NRDB 1114 · an agenda copying Megaprix on-score sees the actual Megaprix (Bifrost fixture)', () => {
  const g = fixture(),
    m = scored(g, 'megaprix_qualifier'),
    copy = scored(g, 'offworld_office')
  exercise(registry[m.id].score!(g, copy))
  assert.equal(copy.counters.agenda, 1)
})
test('NRDB 1132 1163 1175 1219 · excess advancements count against the reduced scoring requirement (fixture)', (t) => {
  const h = fixture()
  standIn(t, h.corp.identity, { mod: { advancement: () => -1 } })
  for (const id of ['embedded_reporting', 'project_ingatan', 'sericulture_expansion', 'off_the_books']) {
    const g = fixture(),
      p = agenda(g, id)
    assert.equal(g.advancement(p), 2)
    p.counters.advancement = 3
    exercise(g.score(p))
    assert.equal(p.counters.agenda, id === 'embedded_reporting' ? 2 : 1)
  }
})
test('NRDB 1162 1218 · discard happens once before Ingatan or Off the Books', () => {
  for (const books of [true, false]) {
    const g = fixture()
    scored(g, books ? 'off_the_books' : 'project_ingatan', 1)
    const t = books ? add(g, 'hedge_fund', 'deck') : add(g, 'palisade')
    if (books) add(g, 'palisade', 'deck')
    start(g)
    for (let i = 0; i < 3; i++) step(g, 'credit')
    step(g, 'end-turn')
    while (g.project('corp').prompt?.includes('Discard down'))
      step(g, 'select', !books && g.project('corp').actions.some((a) => a.card === t.uid) ? t : undefined)
    while (g.active === 'corp') {
      const v = g.project('corp'),
        k = v.actions.find((a) => a.card === t.uid) ?? v.actions[0]
      g.apply('corp', k.key)
    }
    assert.equal(t.zone, books ? 'hand' : 'installed')
    assert.equal(g.corp.hand.length, books ? 6 : 5)
  }
})
test('NRDB 1173 1174 · Archives redirection allows a jack out only after the outermost ice', () => {
  for (const defended of [true, false]) {
    const g = fixture(),
      p = scored(g, 'proprionegation', 1)
    if (defended) live(g, 'tithe', 'archives')
    g.active = 'runner'
    let jacked = false
    exercise(g.makeRun('rd'), (d) => {
      if (idx(d, p) >= 0) return idx(d, p)
      if (idx(d, 'Jack out') >= 0) {
        assert.equal(g.run!.server, 'archives')
        assert.equal(g.flags.encounters ?? 0, defended ? 1 : 0)
        jacked = true
        return idx(d, 'Jack out')
      }
      return pass(d)
    })
    assert.ok(jacked)
  }
})
test('NRDB 1216 1217 · forfeiting Greenmail cannot finance the remaining Biawak rez cost', () => {
  const g = fixture(),
    p = scored(g, 'greenmail'),
    ice = install(g, 'biawak', 'rd')
  g.corp.credits = 0
  exercise(g.rez(ice))
  assert.equal(registry[p.id].abilities, undefined)
  assert.ok(!ice.rezzed)
  assert.equal(p.zone, 'scored')
  g.corp.credits = 4
  exercise(g.rez(ice))
  assert.ok(ice.rezzed)
  assert.equal(g.corp.credits, 4)
  assert.equal(p.zone, 'other')
})
test('NRDB 1277 · consecutive False Leads spend all four allotted Runner clicks', () => {
  const g = fixture()
  start(g)
  const a = scored(g, 'false_lead'),
    b = scored(g, 'false_lead')
  while (g.active === 'corp')
    step(
      g,
      g.project('corp').phase === 'action'
        ? g.corp.clicks
          ? 'credit'
          : 'end-turn'
        : g.project('corp').phase === 'choice'
        ? 'select'
        : 'continue',
    )
  assert.equal(g.runner.clicks, 4)
  step(g, 'ability', a)
  step(g, 'ability', b)
  assert.equal(g.runner.clicks, 0)
  assert.ok(!g.project('runner').actions.some((a) => a.kind === 'credit'))
})
test('NRDB 1330 1328 1329 · installing Word on the Street during Azef costs cannot add a new cost', () => {
  for (const fresh of [false, true]) {
    const g = fixture()
    identity(g, 'ob_superheavy_logistics_extract_export_excel')
    identity(g, 'barry_baz_wong_tri_maf_veteran')
    const p = agenda(g, 'azef_protocol'),
      t = live(g, 'nico_campaign'),
      ice = add(g, 'tithe', 'deck'),
      word = add(g, 'word_on_the_street')
    if (!fresh) g.serial++
    const pool = g.runner.credits
    exercise(g.score(p), (d) => pick(d, t, ice, word, 'Yes', 'R&D', 'Decline'))
    assert.equal(p.zone, 'scored')
    assert.equal(word.zone, fresh ? 'installed' : 'discard')
    assert.equal(g.runner.credits, pool - word.card.cost! + (fresh ? 0 : 4))
  }
})
test('NRDB 1343 1344 1345 1346 1347 1349 · Lotus respects locations and regions and restores moved upgrade abilities', () => {
  const g = fixture(),
    p = scored(g, 'lotus_haze', 3),
    grid = live(g, 'tranquility_home_grid')
  live(g, 'la_costa_grid')
  const dest = live(g, 'nico_campaign')
  g.flags = {}
  const pool = g.corp.credits
  install(g, 'nico_campaign', grid.server)
  assert.equal(g.corp.credits, pool + 2)
  const r = run(g)
  r.server = grid.server!
  r.flags.blankRoot = 1
  assert.ok(!g.activeCards().includes(grid))
  use(g, p, (d) => {
    if (idx(d, grid) >= 0) return idx(d, grid)
    assert.deepEqual(
      d.options.map((o) => o.label),
      ['Server 3'],
    )
    return 0
  })
  assert.equal(grid.server, dest.server)
  assert.ok(g.activeCards().includes(grid) && dest.rezzed)
  install(g, 'malapert_data_vault', dest.server)
  assert.equal(g.corp.credits, pool + 4)
})
test('NRDB 425 · Vacheron counts as a theft through Whistleblower and keeps counters across score areas (fixture)', () => {
  const g = fixture(),
    v = add(g, 'project_vacheron'),
    r = run(g)
  r.freeStealTitles = new Set([v.id])
  exercise(g.access(v))
  assert.equal(g.flags.stolenPoints, 3)
  assert.equal(g.runner.points, 0)
  g.flags.lastSteal = g.flags.steal
  assert.ok(g.canPlay(add(g, 'game_over')))
  g.move(v, 'scored', 'corp')
  assert.equal(g.mod('points', v), 0)
  assert.equal(v.counters.agenda, 4)
  g.active = 'runner'
  exercise(g.emit('turnStart'))
  assert.equal(v.counters.agenda, 4)
  g.move(v, 'scored', 'runner')
  assert.equal(v.counters.agenda, 8)
  const hosted = add(g, v.id)
  g.host(install(g, 'leech'), hosted)
  g.move(hosted, 'scored', 'runner')
  assert.equal(g.mod('points', hosted), -3)
  assert.equal(hosted.counters.agenda, 4)
})
test('NRDB 395 · copied Divested Trust outside the score area cannot forfeit (fixture)', () => {
  const g = fixture(),
    copy = live(g, 'nico_campaign'),
    agenda = add(g, 'greenmail')
  g.move(agenda, 'scored', 'runner')
  exercise(registry.divested_trust.on!.steal(g, copy, agenda), () => assert.fail('non-agenda cannot forfeit'))
  assert.equal(agenda.zone, 'scored')
})
