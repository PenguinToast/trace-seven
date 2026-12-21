import { msg } from '../../engine/messages.ts'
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
import type { Decision } from '../../engine/api.ts'
import { mark, sabotage } from '../../engine/cards/shared/events.ts'
import { validate, cards, decks } from '../../catalog.ts'
const ob = 'ob_superheavy_logistics_extract_export_excel'
test('NRDB 374 512 513 · Jinteki and Lat check hand and Archives after the discard step', () => {
  const g = fixture()
  identity(g, 'jinteki_restoring_humanity')
  identity(g, 'lat_ethical_freelancer')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  assert.equal(g.corp.credits, 8)
  step(g, 'select')
  assert.equal(g.corp.credits, 9)
  assert.ok(!g.corp.discard[0].faceup)
  for (let i = 0; i < 4; i++) step(g, i ? 'credit' : 'draw')
  step(g, 'end-turn')
  step(g, 'select')
  assert.equal(g.runner.hand.length, 5)
  step(g, 'choice')
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.active, 'corp')
})
test('NRDB 382 825 · MirrorMorph bonus has no intervening rez and terminal plays end the action phase (fixture)', () => {
  for (const terminal of [true, false]) {
    const g = fixture()
    identity(g, 'mirrormorph_endless_iteration')
    const calvin = add(g, 'calvin_b4l3y')
    const op = add(g, 'hedge_fund')
    if (terminal) op.card = { ...op.card, subtypes: [...op.card.subtypes, 'terminal'] }
    start(g)
    g.flags.blank = 1
    step(g, 'credit')
    g.flags.blank = 0
    step(g, 'draw')
    step(g, 'play', terminal ? op : calvin)
    if (terminal) {
      const rewards = g.project('corp').actions
      assert.ok(!rewards.some(a => a.mode === 'action'))
      g.apply('corp', rewards.find(a => a.mode === 'gain')!.key)
      assert.equal(g.corp.clicks, 0)
      assert.equal(g.corp.credits, 11)
    } else {
      const bonus = g.project('corp').actions.find((a) => a.mode === 'action')!
      g.apply('corp', bonus.key)
      assert.ok(
        !g
          .project('corp')
          .actions.some((a) => a.kind === 'rez' || (a.kind === 'advance' && a.card === calvin.uid)),
      )
      assert.equal(g.corp.clicks, 1)
    }
  }
})
test('NRDB 400 · fresh Hoshiko starts front and running empty Archives does not flip her (fixture)', () => {
  const g = fixture(),
    h = identity(g, 'hoshiko_shiro_untold_protagonist')
  g.active = 'runner'
  exercise(g.makeRun('archives'), pass)
  exercise(g.emit('turnEnd'))
  assert.ok(!h.marks.face)
  exercise(g.access(add(g, 'hedge_fund')))
  exercise(g.emit('turnEnd'))
  assert.equal(h.marks.face, 1)
})
test('NRDB 438 · GameNET sees only actual Corp-caused losses or payments during the run (fixture)', (t) => {
  const g = fixture()
  identity(g, 'gamenet_where_dreams_are_real')
  const q = live(g, 'nico_campaign')
  run(g)
  standIn(t, q, {
    on: {
      demand: function* (g) {
        g.gain('runner', -1)
        if (g.money('runner') >= 4) yield* g.fund('runner', 4)
      },
    },
    mod: { stealCost: () => 8 },
  })
  g.runner.credits = 0
  exercise(g.emit('demand'))
  assert.equal(g.corp.credits, 5)
  g.runner.credits = 5
  exercise(g.emit('demand'))
  assert.equal(g.corp.credits, 7)
  g.runner.credits = 20
  exercise(g.access(add(g, 'bellona')))
  assert.equal(g.corp.credits, 8)
  assert.equal(g.runner.credits, 7)
  exercise(g.access(add(g, 'nanoetching_matrix')), (d) => pick(d, /^Trash/))
  assert.equal(g.corp.credits, 8)
  g.run = undefined
  exercise(g.emit('demand'))
  assert.equal(g.corp.credits, 8)
})
test('NRDB 444 · restoring Earth Station game-trashes every other remote including ice (fixture)', () => {
  const g = fixture()
  identity(g, 'earth_station_sea_headquarters')
  const a = install(g, 'nico_campaign', 'new')
  g.flags.blank = 1
  const b = live(g, 'nanoetching_matrix'),
    ice = live(g, 'tithe', b.server)
  g.flags.blank = 0
  exercise(g.emit('unblanked'), (d) => idx(d, 'Server 1'))
  assert.equal(a.zone, 'installed')
  assert.equal(b.marks.byGame, 1)
  assert.equal(ice.marks.byGame, 1)
})
test('NRDB 465 466 · Zahya counts repeated accesses to the same card on an unsuccessful run', () => {
  const g = fixture()
  identity(g, 'zahya_sadeghi_versatile_smuggler')
  const r = run(g)
  const p = add(g, 'hedge_fund', 'deck')
  exercise(g.access(p))
  exercise(g.access(p))
  r.ended = true
  exercise(g.emit('runEnd'))
  assert.equal(g.runner.credits, 7)
})
test('NRDB 479 · Tāo moves the Runner with the encountered ice', () => {
  const g = fixture(),
    a = live(g, 'tithe', 'rd'),
    b = install(g, 'palisade', 'hq'),
    r = run(g)
  identity(g, 'tao_salonga_telepresence_magician')
  r.ice = a
  exercise(g.emit('score'), (d) => pick(d, a, b))
  assert.equal(r.server, 'hq')
  assert.equal(r.ice, a)
  assert.equal(r.position, 1)
  for (const side of ['runner', 'corp'] as const) {
    const event = g.project(side).events!.find(e => e.kind === 'iceSwap')
    assert.equal(event?.side, 'runner')
    assert.equal(event?.first, a.uid)
    assert.equal(event?.second, b.uid)
  }
})
test('NRDB 480 · Tāo must prove ice is a legal bioroid for the new host (Awakening Center fixture)', (t) => {
  const g = fixture()
  identity(g, 'tao_salonga_telepresence_magician')
  const host = live(g, 'nico_campaign')
  const inside = add(g, 'ansel_1_0')
  const valid = live(g, inside.id, 'hq')
  install(g, inside.id, 'rd')
  live(g, 'tithe', 'archives')
  standIn(t, host, { mod: { canHostIce: (g, p, t) => +g.subtype(t!, 'bioroid') } })
  g.host(host, inside, false)
  inside.zone = 'installed'
  exercise(g.emit('score'), (d) => {
    if (idx(d, inside) >= 0) return idx(d, inside)
    assert.deepEqual(
      d.options.map((o) => o.card),
      [valid.uid],
    )
    return 0
  })
  assert.equal(valid.host, host)
  assert.ok(valid.rezzed)
  assert.equal(inside.server, 'hq')
})
test('NRDB 528 554 555 · Reality Plus waits for a tag actually taken, including Public Trail (fixture)', (t) => {
  const g = fixture()
  identity(g, 'nbn_reality_plus')
  standIn(t, g.runner.identity, {
    on: {
      beforeTag: function* (g) {
        if (!g.flags.prevented) {
          g.flags.incomingTags = 0
          g.flags.prevented = 1
        }
      },
    },
  })
  exercise(g.tag(1))
  assert.equal(g.corp.credits, 5)
  g.flags.lastSuccess = 1
  const q = add(g, 'public_trail')
  exercise(g.play(q))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 7 - q.card.cost!)
})
test('NRDB 540 542 · Built to Last rewards each advance from zero, never consecutive advances (fixture)', () => {
  const g = fixture()
  identity(g, 'weyland_consortium_built_to_last')
  const p = install(g, 'offworld_office', 'new')
  for (const n of [1, 2, 1, 2, 3]) {
    p.counters.advancement = n
    exercise(g.emit('advance', p))
  }
  assert.equal(g.corp.credits, 9)
})
test('NRDB 595 599 600 601 602 · sabotage commits HQ choices without deck previews and exhausts both sources if necessary', () => {
  for (const [hq, rd] of [
    [1, 1],
    [0, 1],
    [1, 3],
    [3, 1],
  ]) {
    const g = fixture()
    install(g, 'demolisher')
    g.corp.deck.length = rd
    g.corp.hand.length = hq
    exercise(sabotage(g, 2), (d) => {
      assert.equal(g.corp.discard.length, 0)
      assert.ok(d.options.filter((o) => o.card).every((o) => g.corp.hand.some((p) => p.uid === o.card)))
      return rd === 1 ? pick(d, 'Decline') : 0
    })
    assert.equal(g.corp.discard.length, Math.min(hq + rd, 2))
    assert.equal(g.runner.credits, 5)
    assert.ok(g.corp.discard.every((t) => !t.faceup && !t.marks.runnerTrash))
  }
})
test('NRDB 626 627 628 629 · mark lasts exactly the turn independent of which cards remain', () => {
  const g = fixture()
  identity(g, 'nyusha_sable_sintashta_symphonic_prodigy')
  start(g)
  while (g.active === 'corp')
    step(g, g.project('corp').phase === 'action' ? (g.corp.clicks ? 'credit' : 'end-turn') : 'select')
  const first = mark(g)
  g.flags.blank = 1
  assert.equal(mark(g), first)
  g.flags.blank = 0
  assert.equal(mark(g), first)
  while (g.active === 'runner') step(g, g.runner.clicks ? 'credit' : 'end-turn')
  assert.ok(!g.flags['mark:' + first])
  run(g).server = first
  exercise(g.emit('success'))
  assert.equal(g.runner.clicks, 0)
  const h = fixture()
  h.active = 'runner'
  exercise(h.emit('turnStart'))
  identity(h, 'nyusha_sable_sintashta_symphonic_prodigy')
  assert.ok(!Object.keys(h.flags).some((k) => k.startsWith('mark:')))
})
test('NRDB 693 694 695 · Pravdivost can improve the approached trap after all paid and jack-out windows', () => {
  const g = fixture(),
    p = install(g, 'chekist_scion', 'new')
  identity(g, 'pravdivost_consulting_political_solutions')
  g.active = 'runner'
  g.apply('corp', 'windows')
  g.apply('runner', 'windows')
  exercise(g.makeRun(p.server!), (d) => {
    if (g.flags.success) assert.ok(!d.options.some((o) => ['jack-out', 'ability', 'rez'].includes(o.kind)))
    if (d.prompt === 'Place 1 advancement?') return idx(d, p)
    return pass(d)
  })
  assert.equal(g.runner.tags, 2)
})
test('NRDB 780 781 824 · neutral is factionless, singleton overrides copy limits and Ampère caps faction agendas', () => {
  const g = fixture(),
    nova = identity(g, 'nova_initiumia_catalyst_impetus'),
    res = live(g, 'storgotic_resonator')
  exercise(g.trashMany([add(g, 'sure_gamble')], 'corp'))
  assert.ok(!res.counters.power)
  const errors = validate({
    ...decks['starter-runner'],
    format: 'open',
    identity: nova.id,
    cards: { matryoshka: 6 },
  })
  assert.ok(errors.some((e) => e.includes('1 to 1')))
  const amp = 'ampere_cybernetics_for_anyone',
    agendas = Object.values(cards).filter((c) => c.type === 'agenda')
  for (const n of [2, 3]) {
    const list = agendas.filter((t) => t.faction === 'neutral_corp')
    for (const faction of new Set(agendas.filter((t) => t.faction !== 'neutral_corp').map((t) => t.faction)))
      list.push(...agendas.filter((t) => t.faction === faction).slice(0, n))
    const failures = validate({
      ...decks['starter-corp'],
      format: 'open',
      identity: amp,
      cards: Object.fromEntries(list.map((c) => [c.id, 1])),
    })
    assert.equal(failures.filter((e) => e.startsWith('Ampère')).length, n === 3 ? 4 : 0)
  }
})
test('NRDB 783 · preventing Thule damage costs neither credits nor clicks (fixture)', (t) => {
  const g = fixture()
  identity(g, 'thule_subsea_safety_below')
  standIn(t, g.runner.identity, {
    on: {
      beforeDamage: function* (g) {
        g.flags['damage:core'] = 0
      },
    },
  })
  g.runner.clicks = 1
  exercise(g.access(add(g, 'greenmail')), (d) => pick(d, 'No'))
  assert.equal(g.runner.clicks, 1)
  assert.equal(g.runner.credits, 5)
  assert.equal(g.runner.core, 0)
})
test('Thule collects the entire cost before Heinlein empties the remaining pool', () => {
  for (const server of ['rd', 'hq']) {
    const g = fixture()
    identity(g, 'thule_subsea_safety_below')
    live(g, 'heinlein_grid', server)
    run(g).phase = 'access'
    g.runner.clicks = 1
    g.runner.credits = 5
    exercise(g.access(add(g, 'greenmail', 'deck')), d => pick(d, 'Yes'))
    assert.equal(g.runner.core, 0)
    assert.equal(g.runner.clicks, 0)
    assert.equal(g.runner.credits, server === 'rd' ? 0 : 3)
  }
})
test('NRDB 784 · sabotage during Archives adds facedown candidates to the ongoing breach', () => {
  const g = fixture()
  identity(g, 'thule_subsea_safety_below')
  identity(g, 'esa_afontov_eco_insurrectionist')
  const r = run(g)
  r.server = 'archives'
  g.active = 'runner'
  const a = add(g, 'hedge_fund'),
    b = add(g, 'palisade')
  add(g, 'offworld_office', 'discard')
  exercise(g.breach('archives'), (d) => pick(d, 'Yes', a, b))
  assert.equal(r.accessed, 3)
  assert.ok(!a.faceup && !b.faceup)
})
test('NRDB 792 · placed counters do not invalidate Issuaq', () => {
  const g = fixture(),
    id = identity(g, 'issuaq_adaptics_sustaining_diversity'),
    p = agenda(g, 'offworld_office')
  p.counters.advancement -= 2
  g.serial++
  exercise(g.play(add(g, 'seamless_launch')), (d) => idx(d, p))
  exercise(g.score(p))
  assert.equal(id.counters.power, 1)
})
test('NRDB 830 831 · Arissana must act before the Corp passes and cannot host on non-installed ice (fixture)', () => {
  const g = fixture()
  identity(g, 'arissana_rocha_nahu_street_artist')
  const trojan = add(g, 'botulus')
  assert.ok(!g.canInstall(trojan))
  install(g, 'palisade', 'rd')
  g.active = 'runner'
  const priority: string[] = []
  exercise(g.makeRun('rd'), (d) => {
    if (d.phase === 'approach-ice') priority.push(d.side)
    if (d.phase === 'movement') assert.equal(g.run!.flags.passed, 1)
    return pick(d, 'Jack out', 'Pass priority', 'Leave unrezzed')
  })
  assert.deepEqual(priority, ['runner', 'corp'])
})
test('NRDB 556 · an accessed trap drawn by Reality Plus cannot be trashed (Snare fixture)', () => {
  const g = fixture(),
    q = add(g, 'behold', 'deck')
  identity(g, 'nbn_reality_plus')
  exercise(g.access(q), (d) => {
    assert.notEqual(d.phase, 'access')
    return pick(d, 'Yes', 'Draw 2 cards')
  })
  assert.equal(q.zone, 'hand')
})
test('NRDB 699 705 706 · Ob resolves an Anemone rez before ending the run and skips all install and rez taxes (fixture)', () => {
  const g = fixture()
  identity(g, ob)
  const source = live(g, 'f2p', 'rd')
  install(g, 'tithe', 'rd')
  const target = add(g, 'anemone', 'deck'),
    r = run(g)
  r.source = add(g, 'tread_lightly')
  g.move(r.source, 'other')
  r.source.marks.resolving = 1
  g.corp.credits = 0
  const ability = function* () {
    yield* g.trashMany([source], 'corp')
    assert.ok(!r.ended && target.rezzed)
    g.endRun()
  }
  exercise(ability(), (d) =>
    pick(d, 'Yes', target, 'R&D', ...(d.prompt?.startsWith('Trash an existing') ? ['Decline'] : [])),
  )
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.corp.credits, 0)
})
test('NRDB 700 708 1245 · Ob uses printed non-agenda costs even for discounted Biawak; a zero still shuffles', () => {
  for (const cost of [0, 5]) {
    const g = fixture(),
      id = identity(g, ob),
      q = live(g, cost ? 'envelopment' : 'nanoetching_matrix', cost ? 'hq' : 'new')
    const b = add(g, 'biawak', 'deck')
    scored(g, 'greenmail')
    const order = g.corp.deck.map((t) => t.id)
    exercise(g.trash(q), (d) => {
      assert.equal(idx(d, b), -1)
      assert.ok(d.options.every((o) => !o.id || cards[o.id].type !== 'agenda'))
      return pick(d, 'Yes', 'Decline')
    })
    assert.equal(id.marks.used, g.serial)
    assert.notDeepEqual(
      g.corp.deck.map((t) => t.id),
      order,
    )
  }
})
test('NRDB 701 702 712 · Ob finishes search and shuffle before Spin Doctor or the ability that paid the trash cost (fixture)', (t) => {
  const g = fixture()
  identity(g, ob)
  g.serial = 1
  const source = live(g, 'tithe', 'rd'),
    spin = add(g, 'spin_doctor', 'deck'),
    hq = add(g, 'spin_doctor')
  const before = g.corp.deck.slice(1).map((q) => q.id)
  let seen = false
  standIn(t, g.runner.identity, {
    on: {
      beforeDraw: function* (g) {
        seen = true
        assert.notDeepEqual(
          g.corp.deck.map((q) => q.id),
          before,
        )
      },
    },
  })
  const ability = function* () {
    yield* g.trash(source)
    assert.ok(seen && spin.rezzed)
    g.move(hq, 'deck')
    g.shuffle('corp')
    yield* g.draw('corp', 3)
  }
  exercise(ability(), (d) => {
    assert.equal(idx(d, hq), -1)
    return pick(d, spin, 'Yes', /new/i)
  })
  assert.equal(g.corp.hand.length, 10)
})
test('NRDB 703 710 · Ob reveals a Daily Quest or declined non-credit rez', () => {
  for (const quest of [true, false]) {
    const g = fixture()
    identity(g, ob)
    const q = live(g, quest ? 'nico_campaign' : 'ansel_1_0', quest ? 'new' : 'hq')
    const t = add(g, quest ? 'daily_quest' : 'piranhas', 'deck')
    exercise(g.trash(q), (d) => pick(d, t, d.prompt?.includes('additional rez') ? 'No' : 'Yes', /new/i))
    assert.equal(t.zone, 'installed')
    assert.ok(!t.rezzed)
    assert.ok(g.project('runner').log.includes('corp reveals ' + t.card.title + ' · ' + g.corp.identity.card.title))
  }
})
test('NRDB 707 709 · installation and uniqueness never trigger Ob', () => {
  const g = fixture(),
    id = identity(g, ob)
  const old = live(g, 'nico_campaign'),
    a = live(g, 'luana_campos'),
    b = live(g, a.id)
  install(g, 'greenmail', old.server)
  assert.equal(old.zone, 'discard')
  assert.equal(a.zone, 'discard')
  assert.ok(b.rezzed)
  assert.notEqual(id.marks.used, g.serial)
})
test('NRDB 711 · ice replaced mid-encounter is outside the Runner (fixture)', () => {
  const g = fixture()
  identity(g, ob)
  const a = live(g, 'envelopment', 'rd'),
    q = add(g, 'f2p', 'deck')
  a.counters.power = 0
  g.active = 'runner'
  exercise(g.makeRun('rd'), (d) =>
    pick(d, q, 'Yes', 'R&D', 'Leave card', 'Pass priority', /^Resolve remaining/),
  )
  assert.ok(q.rezzed)
  assert.equal(g.flags.encounters, 1)
})
test('NRDB 713 715 716 · targets of an ability paid for by trashing can include the Ob install (fixtures)', () => {
  for (const continuation of ['swap', 'advance', 'same root']) {
    const g = fixture()
    identity(g, ob)
    const q = live(g, 'nico_campaign')
    const site = q.server!
    install(g, 'tithe', site)
    const target = add(g, continuation === 'swap' ? 'tithe' : 'malapert_data_vault', 'deck')
    const effect = function* () {
      yield* g.trash(q)
      const choice = g.pick(
        'corp',
        msg('Choose the post-cost target'),
        g
          .installed('corp')
          .filter((c) => continuation !== 'same root' || (c.server === site && c.card.type !== 'ice')),
      )
      const menu = choice.open()
      // This synthetic post-cost target list isn't a registered decision.
      const t = choice.take(pick(menu, target), menu)
      assert.equal(t, target)
      if (continuation === 'swap') g.servers.find((s) => s.id === site)!.ice.reverse()
      else t!.counters.advancement = 1
    }
    exercise(effect(), (d) => pick(d, target, 'Yes', 'Server 1', 'Decline'))
    if (continuation === 'swap') assert.equal(g.servers.find((s) => s.id === site)!.ice[0], target)
    else assert.equal(target.counters.advancement, 1)
  }
})
test('NRDB 717 1232 · Ob cannot install in the vanished remote after its last card leaves (fixture)', () => {
  for (const lamp of [true, false]) {
    const g = fixture()
    identity(g, ob)
    const t = lamp ? install(g, 'greenmail', 'new') : live(g, 'nico_campaign'),
      id = t.server!
    if (lamp) live(g, 'lamplighter', id)
    const r = run(g)
    r.server = id
    const q = add(g, 'malapert_data_vault', 'deck')
    exercise(lamp ? g.access(t) : g.trashMany([t], 'corp'), (d) => {
      if (d.prompt?.includes('Where')) assert.equal(idx(d, 'Server 1'), -1)
      return pick(d, q, 'Yes', /new/i)
    })
    assert.ok(q.rezzed)
    assert.notEqual(q.server, id)
  }
})
test('NRDB 1140 · Baz installs Fransofia after the rez and bypasses that ice', () => {
  const g = fixture()
  identity(g, 'barry_baz_wong_tri_maf_veteran')
  const q = install(g, 'tithe', 'rd'),
    w = add(g, 'fransofia_ward')
  g.corp.credits = 20
  g.active = 'runner'
  exercise(g.makeRun('rd'), (d) => pick(d, q, w, 'Yes', 'Jack out', 'Pass priority'))
  assert.equal(w.zone, 'discard')
  assert.equal(g.runner.hand.length, 5)
})
test('NRDB 1141 1242 · both Baz opportunities precede Hafrún choosing the Boomerang', () => {
  for (const early of [true, false]) {
    const g = fixture()
    identity(g, ob)
    identity(g, 'barry_baz_wong_tri_maf_veteran')
    const fuel = live(g, 'bass_ch1r180g4'),
      ice = install(g, 'stavka', 'rd'),
      haf = add(g, 'hafrun', 'deck'),
      boom = add(g, 'boomerang')
    g.active = 'runner'
    run(g)
    let targeted = false
    exercise(g.rez(ice, Infinity), (d) => {
      if (d.prompt === 'Install from hand?') return pick(d, early || haf.rezzed ? boom : 'Decline', 'Decline')
      if (d.prompt?.includes('Prevent this card')) {
        targeted = true
        return idx(d, boom)
      }
      if (d.prompt?.includes('existing')) return idx(d, 'Decline')
      return pick(d, fuel, haf, ice, 'Yes', 'R&D')
    })
    assert.ok(targeted)
    assert.equal(g.run?.flags['noBreak' + boom.uid], 1)
  }
})
test('NRDB 870 910 912 · Mercury uses the breach server and one access across split breaches, including zero-sub ice (fixture)', () => {
  const g = fixture(),
    id = identity(g, 'mercury_chrome_libertador'),
    ice = live(g, 'konjin', 'archives')
  const r = run(g)
  r.server = 'archives'
  exercise(g.encounterIce(ice), pass)
  assert.ok(!r.flags.broken)
  let grants = 0
  for (const s of ['hq', 'rd'])
    exercise(g.breach(s), (d) => {
      if (d.focus === id) {
        grants++
        return idx(d, 'Yes')
      }
      return pass(d)
    })
  assert.equal(grants, 1)
  assert.equal(r.accessed, 3)
  assert.deepEqual(g.project('corp').log.filter(line => line.includes('extra access')),
    ['Runner gains 1 extra access · ' + id.card.title])
})
test('NRDB 907 908 1159 · R&D installs disclose depth and pay the ice install cost', () => {
  for (const ep of [true, false]) {
    const g = fixture(),
      id = identity(g, ep ? 'epiphany_analytica_nations_undivided' : 'poetri_luxury_brands_all_the_rage')
    const t = add(g, 'tithe', 'deck')
    add(g, 'hedge_fund', 'deck')
    install(g, 'palisade', 'rd')
    const select = (d: Decision) => pick(d, t, 'R&D', 'Decline')
    g.corp.clicks = 1
    id.counters.power = 1
    if (ep) use(g, id, select)
    else exercise(g.emit('score'), select)
    assert.ok(g.project('runner').log.includes('Corp installs card 2 from the top of R&D'))
    assert.equal(t.zone, 'installed')
    assert.equal(g.corp.credits, 4)
  }
})
test('NRDB 944 · Tatu-Bola swapping from HQ qualifies for A Teia', () => {
  const g = fixture(),
    p = live(g, 'tatu_bola'),
    q = add(g, 'tithe'),
    asset = add(g, 'nico_campaign')
  identity(g, 'a_teia_ip_recovery')
  const r = run(g)
  r.server = p.server!
  r.ice = p
  exercise(g.emit('passIce', p), (d) => pick(d, q, asset))
  assert.equal(q.zone, 'installed')
  assert.equal(asset.zone, 'installed')
  assert.notEqual(asset.server, q.server)
})
test('NRDB 946 · A Teia fills the second remote during the first Mitosis installation', () => {
  const g = fixture()
  identity(g, 'a_teia_ip_recovery')
  const a = add(g, 'nico_campaign'),
    b = add(g, 'urtica_cipher')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'mitosis')), (d) => pick(d, a, b, 'Decline'))
  assert.equal(g.servers.length, 5)
  assert.equal(a.counters.advancement, 2)
  assert.equal(b.zone, 'installed')
  assert.ok(!b.counters.advancement)
  assert.ok(!g.installServers(a).some((s) => s.id === 'new'))
})
test('NRDB 1101 1102 · A Teia chooses two remotes and the game, not either player, removes the rest (fixture)', () => {
  const g = fixture()
  identity(g, 'a_teia_ip_recovery')
  g.flags.blank = 1
  const remotes = Array.from({ length: 3 }, () => live(g, 'nico_campaign'))
  const t = live(g, 'kessleroid', remotes[1].server)
  g.flags.blank = 0
  exercise(g.emit('unblanked'), (d) => pick(d, 'Server 1', 'Server 3'))
  assert.equal(g.servers.length, 5)
  assert.equal(remotes[1].marks.byGame, 1)
  assert.equal(t.marks.byGame, 1)
})
test('NRDB 979 · the Corp chooses which HQ card to trash for Sebastião’s connection surcharge', () => {
  const g = fixture()
  identity(g, 'sebastiao_souza_pessoa_activist_organizer')
  const q = install(g, 'avgustina_ivanovskaya'),
    t = add(g, 'hedge_fund')
  g.runner.tags = 1
  start(g)
  step(g, 'trash-resource', q)
  step(g, 'select', t)
  assert.equal(t.zone, 'discard')
  assert.equal(q.zone, 'discard')
})
test('NRDB 980 981 · being tagged differs from having a tag for Sebastião (Paparazzi and Acme fixtures)', (t) => {
  const g = fixture()
  identity(g, 'sebastiao_souza_pessoa_activist_organizer')
  const q = add(g, 'avgustina_ivanovskaya')
  standIn(t, g.corp.identity, { mod: { additionalTags: () => 1 } })
  exercise(g.tag(1))
  assert.equal(q.zone, 'hand')
  registry[g.corp.identity.id] = { mod: { consideredTagged: () => 1 } }
  exercise(g.removeTags(1))
  exercise(g.tag(1), (d) => idx(d, q))
  assert.equal(q.zone, 'installed')
})
test('NRDB 1039 1040 · Nuvem rewards Marrow sabotage and still processes a terminal operation', () => {
  for (const marrow of [true, false]) {
    const g = fixture()
    identity(g, 'nuvem_sa_law_of_the_land')
    const top = g.corp.deck[0]
    if (marrow) {
      install(g, 'marrow')
      exercise(g.score(agenda(g, 'superconducting_hub')), pass)
    } else {
      g.flags.lastSteal = 1
      exercise(g.play(add(g, 'active_policing')), (d) => pick(d, 'Yes', 'Decline'))
    }
    assert.equal(top.zone, 'discard')
    assert.equal(g.corp.credits, 7)
  }
})
test('NRDB 1053 · Thunderbolt strength and subroutine expire together at run end', () => {
  const g = fixture()
  identity(g, 'thunderbolt_armaments_peace_through_power')
  const t = install(g, 'tithe', 'rd')
  g.active = 'runner'
  let checked = false
  exercise(g.makeRun('rd'), (d) => {
    if (d.side === 'corp' && idx(d, t) >= 0) return idx(d, t)
    if (d.phase === 'encounter-ice') {
      checked = true
      assert.equal(g.strength(t), t.card.strength! + 1)
      assert.equal(g.run!.subs.length, 3)
    }
    return pass(d)
  })
  assert.ok(checked)
  assert.equal(g.strength(t), t.card.strength)
  assert.equal(g.subs(t).length, 2)
})
test('NRDB 1131 · Gemilang Arena bonus clicks cannot survive a terminal play', () => {
  const g = fixture(),
    id = identity(g, 'nebula_talent_management_making_stars')
  id.marks.face = 1
  g.flags.lastSteal = 1
  g.corp.clicks = 3
  exercise(g.play(add(g, 'active_policing')), pass)
  assert.equal(g.corp.clicks, 0)
})
test('NRDB 1146 · Dewi checks memory after earlier successful-run instructions resolve', () => {
  const g = fixture(),
    id = identity(g, 'dewi_subrotoputri_pedagogical_dhalang')
  install(g, 'unity')
  install(g, 'cleaver')
  install(g, 'leech')
  const q = add(g, 'fermenter'),
    event = add(g, 'illumination')
  g.active = 'runner'
  g.runner.credits = 15
  exercise(g.play(event), (d) =>
    pick(d, event.card.title, q, 'Decline', 'Yes', 'Leave card', 'Pass priority'),
  )
  assert.equal(g.memory(), g.maxMemory())
  assert.ok(id.marks.face)
})
function runnerTurn(g: ReturnType<typeof fixture>) {
  start(g)
  while (g.active === 'corp') {
    const v = g.project('corp')
    step(
      g,
      v.phase === 'action'
        ? g.corp.clicks
          ? 'credit'
          : 'end-turn'
        : v.phase === 'choice'
        ? 'select'
        : 'continue',
    )
  }
  while (g.project('runner').phase !== 'action') step(g, 'continue')
}
test('NRDB 1147 · negative hand size flatlines before Magdalene can install Memory Diamond', () => {
  const g = fixture()
  identity(g, 'magdalene_keino_chemutai_cryptarchitect')
  add(g, 't400_memory_diamond')
  runnerTurn(g)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  g.runner.core = 6
  step(g, 'end-turn')
  assert.equal(g.winner, 'corp')
  assert.equal(g.reason, 'Flatline')
  const v = g.project('runner')
  assert.deepEqual(v.logMessages!.at(-1)!.cause, { kind: 'entry', at: v.logCount! - 1 })
  assert.deepEqual(v.logMessages!.at(-2)!.cause, { kind: 'rule', rule: 'discard' })
})
test('NRDB 1148 1149 · Magdalene can draw with LilyPAD and spend Coalescence before the turn ends', () => {
  const g = fixture()
  identity(g, 'magdalene_keino_chemutai_cryptarchitect')
  install(g, 'lilypad')
  const p = add(g, 'coalescence')
  runnerTurn(g)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  step(g, 'end-turn')
  step(g, 'select', p)
  step(g, 'select', p)
  assert.match(g.project('runner').prompt!, /Draw 1 card/)
  assert.equal(p.counters.power, 2)
  step(g, 'choice')
  const pool = g.runner.credits
  step(g, 'ability', p)
  assert.equal(g.runner.credits, pool + 2)
  while (g.active === 'runner') step(g, 'continue')
  assert.equal(g.runner.hand.length, 6)
})
test('NRDB 1157 · blanking the attacked root leaves its bioroid subtype available to LEO', () => {
  const g = fixture(),
    leo = identity(g, 'leo_construction_labor_solutions'),
    b = live(g, 'mercia_b4ll4rd')
  install(g, 'palisade', b.server)
  const r = run(g)
  r.server = b.server!
  r.flags.blankRoot = 1
  assert.ok(!g.activeCards().includes(b))
  use(g, leo, (d) => idx(d, b))
  assert.equal(b.zone, 'discard')
  assert.ok(r.ended)
})
test('NRDB 1158 · Maintenance Access changes server after LEO’s last opportunity', () => {
  const g = fixture(),
    leo = identity(g, 'leo_construction_labor_solutions')
  live(g, 'mercia_b4ll4rd', 'hq')
  g.active = 'runner'
  g.runner.clicks = 2
  g.apply('corp', 'windows')
  exercise(g.play(add(g, 'maintenance_access')), (d) => {
    assert.equal(idx(d, leo), -1)
    return pass(d)
  })
  assert.ok(g.flags['success:hq'])
})
test('NRDB 1160 · Poétrï cannot force access to a Byte installed during a breach', () => {
  for (const include of [true, false]) {
    const g = fixture(),
      p = install(g, 'greenmail', 'new'),
      t = add(g, 'byte')
    identity(g, 'poetri_luxury_brands_all_the_rage')
    install(g, 'palisade', p.server)
    const r = run(g)
    r.server = p.server!
    let asked = false
    exercise(g.breach(r.server), (d) => {
      if (d.prompt?.includes('newly installed')) {
        asked = true
        assert.ok(!d.focus)
        return include ? 0 : 1
      }
      return pick(d, t, 'Server 1', 'No', 'Decline')
    })
    assert.ok(asked)
    assert.equal(r.accessed, include ? 2 : 1)
  }
})
test('NRDB 1161 · only previously accessed HQ cards are visible during Poétrï installation', () => {
  for (const known of [true, false]) {
    const g = fixture(),
      visible = add(g, 'nico_campaign'),
      hidden = add(g, 'byte'),
      stolen = add(g, 'greenmail')
    identity(g, 'poetri_luxury_brands_all_the_rage')
    const r = run(g)
    r.server = 'hq'
    r.flags['breaching:hq'] = g.flags['breach:hq'] = 1
    exercise(g.access(visible), pass)
    assert.deepEqual(
      g
        .project('runner')
        .corp.hand.filter((q) => q.id)
        .map((q) => q.id),
      [visible.id],
    )
    exercise(g.access(stolen), (d) => pick(d, known ? visible : hidden, /new/i))
    const log = g.project('runner').log
    assert.equal(log.includes('Corp installs ' + visible.card.title + ' from HQ'), known)
    assert.ok(!log.join(' ').includes(hidden.card.title))
    delete r.flags['breaching:hq']
    assert.ok(!g.project('runner').corp.hand.some((t) => t.id))
    const installed = g.project('runner').servers.flatMap(s => s.root)[0]
    assert.equal(installed.id, undefined)
    assert.equal(installed.seenId, known ? visible.id : undefined)
  }
})
test('NRDB 1170 1171 · Âu Cơ can spend power earned during turn-start and publishes the R&D index only', () => {
  const g = fixture(),
    id = identity(g, 'au_co_the_gold_standard_in_clones')
  const a = live(g, 'reaper_function'),
    b = live(g, 'cohort_guidance_program'),
    hq = g.corp.hand[0],
    target = g.corp.deck[2]
  exercise(g.emit('turnStart'), (d) => pick(d, a.card.title, b.card.title, 'Yes', hq, target))
  assert.equal(id.counters.power, 0)
  assert.equal(target.zone, 'discard')
  assert.ok(g.project('runner').log.includes('Corp trashes card 2 from the top of R&D'))
})
test('NRDB 1186 1187 1188 · Phoenix triggers before breach and only on success with a resolved subroutine', () => {
  const g = fixture()
  identity(g, 'ryo_phoenix_ono_out_of_the_ashes')
  g.active = 'runner'
  exercise(g.makeRun('archives'), pass)
  live(g, 'palisade', 'rd')
  exercise(g.makeRun('rd'), pass)
  assert.equal(g.corp.hand.length, 5)
  live(g, 'tithe', 'hq')
  const chosen = g.corp.hand[1]
  exercise(g.makeRun('hq'), (d) => {
    if (d.side === 'corp' && d.options.some(o => o.card === chosen.uid && o.pickPurpose === 'trash')) {
      assert.equal(g.run!.phase, 'success')
      return pick(d, chosen)
    }
    if (d.phase === 'access') assert.equal(g.corp.hand.length, 4)
    return pass(d)
  })
  assert.equal(chosen.zone, 'discard')
  assert.equal(g.runner.credits, 6)
})
test('NRDB 1189 · Topan and Masterwork offer both orders upon completing an install', () => {
  const g = fixture(),
    m = install(g, 'masterwork_v37'),
    id = identity(g, 'topan_ormas_leader'),
    q = add(g, 't400_memory_diamond')
  g.flags = {}
  g.runner.clicks = 2
  g.active = 'runner'
  let choice = false
  use(g, id, (d) => {
    if (d.prompt?.includes('which ability')) {
      assert.ok(idx(d, m.card.title) >= 0 && idx(d, id.card.title) >= 0)
      choice = true
    }
    return pick(d, q, m.card.title)
  })
  assert.ok(choice)
})
test('NRDB 1211 1212 · BANGUN can turn a Mitosis install faceup and Hermes cannot choose it', () => {
  const g = fixture()
  identity(g, 'bangun_when_disaster_strikes')
  const t = add(g, 'greenmail')
  install(g, 'hermes')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'mitosis')), (d) => pick(d, t, 'Yes', 'Decline'))
  assert.ok(t.faceup)
  const down = install(g, 'nico_campaign', 'new')
  exercise(g.emit('score'), (d) => {
    assert.equal(idx(d, t), -1)
    return idx(d, down)
  })
  assert.equal(down.zone, 'hand')
  assert.equal(t.zone, 'installed')
})
test('NRDB 1213 · Sebastião gets the tag window only after BANGUN damage', () => {
  const g = fixture()
  identity(g, 'bangun_when_disaster_strikes')
  identity(g, 'sebastiao_souza_pessoa_activist_organizer')
  const p = install(g, 'greenmail', 'new')
  p.faceup = true
  for (let n = 0; n < 3; n++) add(g, 'avgustina_ivanovskaya')
  let offered = false
  exercise(g.access(p), (d) => {
    if (d.prompt === 'Install from hand?') {
      offered = true
      assert.equal(g.runner.discard.length, 2)
      assert.equal(g.runner.tags, 1)
    }
    return pass(d)
  })
  assert.ok(offered)
})
test('NRDB 1214 · Whistleblower steals the named agenda before BANGUN can punish its access', () => {
  const g = fixture()
  identity(g, 'bangun_when_disaster_strikes')
  const t = install(g, 'greenmail', 'new')
  t.faceup = true
  install(g, 'whistleblower')
  g.active = 'runner'
  exercise(g.makeRun(t.server!), (d) => pick(d, 'Yes', t.card.title, 'Pass priority'))
  assert.equal(t.zone, 'scored')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.hand.length, 5)
})
test('NRDB 1215 · Zwicky draws after the first Mindscaping instruction and before the return', () => {
  const g = fixture(),
    id = identity(g, 'the_zwicky_group_invisible_hands'),
    t = g.corp.deck[2]
  let drawn = false
  exercise(g.play(add(g, 'mindscaping')), (d) => {
    if (d.focus === id) {
      assert.equal(g.corp.hand.length, 7)
      drawn = true
    }
    if (d.prompt === 'Put on top of R&D') {
      assert.ok(drawn)
      return idx(d, t)
    }
    return 0
  })
  assert.equal(g.corp.deck[0], t)
  assert.equal(g.corp.hand.length, 7)
})
const hiram = 'hiram_0mission_svensson_shadow_of_the_past'
function lookCount(g: ReturnType<typeof fixture>) {
  return g.project('runner').log.filter((s) => s.startsWith(g.runner.identity.card.title + ' · ')).length
}
test('NRDB 1300 1307 1308 · Hiram sees each install, never uniqueness, host loss or exposure', () => {
  const g = fixture(),
    id = identity(g, hiram)
  g.active = 'runner'
  const a = install(g, 'masterwork_v37')
  install(g, a.id)
  assert.equal(a.zone, 'discard')
  assert.equal(lookCount(g), 2)
  const prog = install(g, 'leech'),
    child = add(g, 'boomerang')
  g.host(prog, child, false)
  exercise(g.trash(prog))
  assert.equal(child.zone, 'discard')
  assert.equal(lookCount(g), 2)
  assert.ok(!g.project('corp').log.some((l) => l.startsWith(id.card.title + ' · ')))
  assert.ok(!g.flags.revealed)
})
test('NRDB 1301 · Hiram may inspect before Boomerang chooses an ice', () => {
  const g = fixture(),
    id = identity(g, hiram),
    target = install(g, 'palisade', 'rd'),
    b = add(g, 'boomerang')
  exercise(g.install(b), (d) => {
    if (idx(d, target) >= 0) {
      assert.equal(lookCount(g), 1)
      return idx(d, target)
    }
    return idx(d, id.card.title)
  })
  assert.equal(b.marks[target.uid], 1)
})
test('NRDB 1302 · Time Bomb’s sabotage finishes before Hiram looks at R&D', () => {
  const g = fixture()
  identity(g, hiram)
  g.flags['success:rd'] = 1
  g.active = 'runner'
  const timer = install(g, 'time_bomb')
  timer.counters.power = 3
  const top = add(g, 'byte', 'deck')
  for (let n = 0; n < 3; n++) add(g, 'palisade', 'deck')
  exercise(g.emit('turnStart'), pass)
  assert.equal(timer.zone, 'discard')
  assert.equal(g.corp.deck[0], top)
  const events = g.project('runner').events!
  const batch = events.find(e => e.kind === 'sabotage')!
  assert.equal(batch.source, 'time_bomb')
  assert.deepEqual([batch.hq, batch.rd], [0, 3])
  assert.deepEqual(events.filter(e => e.kind === 'trash').map(e => e.id), ['time_bomb'])
  assert.ok(g.project('runner').log.includes(g.runner.identity.card.title + ' · ' + top.card.title))
})
test('NRDB 1303 1306 · Hiram looks after hardware costs, before the breach or choosing what to derez', () => {
  for (const catalog of [true, false]) {
    const g = fixture()
    identity(g, hiram)
    g.active = 'runner'
    const t = install(g, catalog ? 'cataloguer' : 'maglectric_rapid_748_mod'),
      corp = live(g, 'nico_campaign')
    let observed = false
    const select = (d: Decision) => {
      if (catalog ? d.phase === 'access' : idx(d, corp) >= 0) {
        observed = true
        assert.equal(lookCount(g), 2)
        assert.equal(t.zone, 'discard')
      }
      return pick(d, 'Yes', corp, 'Leave card')
    }
    if (catalog) {
      g.runner.clicks = 1
      g.flags['success:rd'] = 1
      t.counters.power = 1
      use(g, t, select)
    } else {
      run(g).server = 'hq'
      exercise(g.emit('success'), select)
    }
    assert.ok(observed)
  }
})
test('NRDB 1172 1304 1305 · Semak-samun’s Runner damage cost triggers Hiram but not Âu Cơ', () => {
  for (const paid of [true, false]) {
    const g = fixture()
    identity(g, hiram)
    const corp = identity(g, 'au_co_the_gold_standard_in_clones')
    const ice = live(g, paid ? 'semak_samun' : 'tithe', 'rd')
    g.active = 'runner'
    run(g)
    for (const q of g.runner.hand.slice()) g.move(q, 'deck')
    for (let i = 0; i < 3; i++) add(g, 'boomerang')
    exercise(g.encounterIce(ice), (d) => pick(d, 'Suffer 3 net damage', /^Resolve remaining/))
    assert.equal(corp.counters.power ?? 0, paid ? 0 : 1)
    assert.equal(lookCount(g), paid ? 3 : 0)
  }
})
test('NRDB 1337 1338 1339 1340 · Méliès secretly predicts the attacked central, including Eru and Maintenance Access', () => {
  const id = 'melies_u_only_the_brightest'
  for (const mode of ['eru', 'maintenance', 'miss', 'no run']) {
    const g = fixture(),
      p = identity(g, id)
    const choice = mode === 'eru' ? 2 : mode === 'miss' ? 1 : 0
    exercise(g.emit('turnEnd'), () => choice)
    assert.ok(!g.project('runner').corp.identity.face)
    g.active = 'runner'
    g.runner.clicks = 3
    let correct = false
    const top = add(g, 'hedge_fund', 'deck')
    const chooser = (d: Decision) => {
      if (d.side === 'corp' && d.prompt?.startsWith('Trash ')) correct = true
      return pass(d)
    }
    if (mode === 'eru') use(g, install(g, 'eru_ayase_pessoa'), chooser)
    else if (mode !== 'no run') exercise(g.play(add(g, 'maintenance_access')), chooser)
    if (mode === 'eru') assert.ok(g.flags['breach:rd'])
    assert.equal(correct, mode === 'eru' || mode === 'maintenance')
    assert.equal(top.zone, 'deck')
    assert.equal(p.marks.face ?? 0, mode === 'no run' ? 0 : choice + 1)
    const funds = g.corp.credits
    exercise(g.emit('actionEnd'))
    assert.equal(g.corp.credits, funds + (mode === 'no run' ? 1 : 0))
    exercise(g.emit('turnEnd'))
    assert.ok(!p.marks.face)
  }
})
test('NRDB 1383 · Earth Station must be paid before receiving bad publicity credits', () => {
  const g = fixture()
  identity(g, 'earth_station_sea_headquarters')
  g.corp.badPub = 1
  g.runner.credits = 0
  exercise(g.makeRun('hq'))
  assert.ok(!g.flags.runs)
  g.runner.credits = 1
  exercise(g.makeRun('hq'), (d) => {
    assert.equal(g.run!.credits, 1)
    assert.equal(g.runner.credits, 0)
    return idx(d, 'Jack out')
  })
})
test('NRDB 1395 · Reality Plus pays after the Transfer loss and before the Runner gains twice that loss', () => {
  const g = fixture(),
    id = identity(g, 'nbn_reality_plus'),
    p = add(g, 'transfer_of_wealth')
  g.corp.credits = 1
  g.active = 'runner'
  let seen = false
  exercise(g.play(p), (d) => {
    if (d.focus === id) {
      seen = true
      assert.equal(g.corp.credits, 0)
      assert.equal(g.runner.credits, 5 - p.card.cost!)
      return d.options.findIndex(a => a.mode === 'gain')
    }
    return pass(d)
  })
  assert.ok(seen)
  assert.equal(g.corp.credits, 2)
  assert.equal(g.runner.credits, 7 - p.card.cost!)
})
test('NRDB 374 · Lat and another end-of-turn draw check hand size in the chosen order (Safety First fixture)', (t) => {
  const g = fixture(),
    id = identity(g, 'lat_ethical_freelancer'),
    source = install(g, 'leech')
  g.active = 'runner'
  g.runner.hand.length = g.corp.hand.length = 2
  standIn(t, source, {
    on: {
      turnEnd: function* (g) {
        if (g.runner.hand.length < 3) yield* g.draw('runner', 1)
      },
    },
  })
  let asked = false
  exercise(g.emit('turnEnd'), (d) => {
    if (d.focus === id) asked = true
    return pick(d, source.card.title)
  })
  assert.ok(!asked)
  assert.equal(g.runner.hand.length, 3)
})
test('NRDB 438 · GameNET sees Runner payment to F2P, trace and Psi ice once per payment', () => {
  for (const id of ['f2p', 'trebuchet', 'konjin']) {
    const g = fixture()
    identity(g, 'gamenet_where_dreams_are_real')
    g.active = 'runner'
    const ice = live(g, id, 'rd')
    run(g)
    let paid = false
    exercise(g.encounterIce(ice), (d) => {
      if (d.side === 'runner' && !paid) {
        if (d.phase === 'choice' && d.options.some(o => o.mode === 1)) {
          paid = true
          return d.options.findIndex(o => o.mode === 1)
        }
        if (idx(d, ice) >= 0 && id === 'f2p') {
          paid = true
          return idx(d, ice)
        }
      }
      return pass(d)
    })
    assert.ok(paid)
    assert.equal(g.corp.credits, 6)
  }
})
