import { isVisible } from '../../engine/projection.ts'
import {
  test,
  assert,
  cards,
  fixture,
  create,
  advance,
  installed,
  label,
  choose,
  chooseAbility,
  play,
  pile,
  inRun,
  use,
  act,
  identity,
} from './actionCases.ts'

test('NRDB 1036 1037 1038 1049 1050 · Holo Man targets unadvanceable cards and distinguishes a deck install, unlike Business as Usual (Jinja fixture)', () => {
  const g = fixture('corp'),
    p = installed(g, 'the_holo_man', 'hq')
  const a = installed(g, 'nico_campaign', 'new'),
    t = installed(g, 'colossus', a.server)
  advance(g.emit('turnStart'), (d) => {
    if (d.focus === p) {
      assert.ok(!d.options.some((o) => /new/i.test(o.label)))
      return label(d, 'Server 1')
    }
  })
  assert.equal(p.server, a.server)
  delete g.flags.installedHQ
  advance(g.install(create(g, 'palisade', 'deck'), 'hq'))
  use(g, p, choose('Nico'))
  assert.equal(a.counters.advancement, 3)
  g.runner.points = g.runner.extraPoints = 3
  t.counters.virus = 2
  play(g, 'business_as_usual', (d) => {
    if (d.prompt?.includes('Add an advancement')) assert.ok(!d.options.some((o) => o.card === a.uid))
    return label(d, 'Colossus')
  })
  assert.equal(t.counters.advancement, 1)
  assert.ok(!t.counters.virus)
})
test('NRDB 1051 1052 · Isaac places advancement on moving between roots, never on initial install (swap fixture)', () => {
  const g = fixture('corp'),
    a = installed(g, 'palisade', 'hq'),
    b = installed(g, 'palisade', 'rd')
  const q = installed(g, 'isaac_liberdade', 'hq')
  assert.ok(!a.counters.advancement)
  g.servers[0].root.pop()
  g.servers[1].root.push(q)
  q.server = 'rd'
  advance(g.emit('moveGrid', q), choose('Palisade'))
  assert.equal(b.counters.advancement, 1)
})
test('NRDB 1064 · Active Policing can deny two clicks at threat', () => {
  const g = fixture('corp')
  g.flags.lastTrash = 1
  g.runner.extraPoints = g.runner.points = 3
  play(g, 'active_policing')
  assert.equal(g.flags.nextClicks, -2)
  assert.equal(g.corp.credits, 18)
})
test('NRDB 1065 · Uniqueness removes the old ice before Brasília can derez it', () => {
  const g = fixture(),
    old = installed(g, 'cloud_eater', 'rd')
  installed(g, 'brasilia_government_grid', 'hq')
  const next = create(g, 'cloud_eater')
  advance(g.install(next, 'hq'))
  const r = inRun(g)
  advance(g.rez(next), (d) => {
    assert.ok(!d.options.some((o) => o.card === old.uid))
    return undefined
  })
  assert.equal(old.zone, 'discard')
  assert.ok(!r.flags['strength:' + next.uid])
})
test('NRDB 1078 · Bring Them Home returns revealed cards in random order without a choice', () => {
  const orders = new Set()
  for (const roll of [0, 1]) {
    const g = fixture('corp')
    g.flags.lastTrash = 1
    create(g, 'cleaver')
    create(g, 'unity')
    let n = 0
    g.random = () => (++n === 3 ? roll : 0)
    play(g, 'bring_them_home', () => {
      assert.fail('Unexpected order choice')
    })
    orders.add(g.runner.deck[0].id)
  }
  assert.equal(orders.size, 2)
})
test('NRDB 1136 1137 · IP Enforcement checks printed points and can target printed zero without tags (zero-point fixture)', () => {
  const g = fixture('corp'),
    a = create(g, 'offworld_office'),
    b = create(g, 'nightmare_archive')
  a.card = { ...a.card, points: 0 }
  g.move(b, 'scored', 'runner')
  g.move(a, 'scored', 'runner')
  play(g, 'ip_enforcement', (d) => {
    assert.ok(!d.options.some((o) => o.card === b.uid))
    return undefined
  })
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'scored')
  assert.equal(g.corp.credits, 20)
})
test('NRDB 1139 · Touch-ups lets the Corp choose two among several matching grip cards', () => {
  const g = fixture('corp')
  installed(g, 'offworld_office', 'new')
  const a = create(g, 'sure_gamble'),
    b = create(g, 'moshing'),
    c = create(g, 'overclock')
  play(g, 'touch_ups', (d) => {
    assert.equal(d.side, 'corp')
    return label(d, 'Sure Gamble') ?? label(d, 'Moshing')
  })
  assert.equal(a.zone, 'deck')
  assert.equal(b.zone, 'deck')
  assert.equal(c.zone, 'hand')
})
test('NRDB 1145 · Baz installs Fransofia between ice rez and encounter, enabling her bypass', () => {
  const g = fixture()
  identity(g, 'barry_baz_wong_tri_maf_veteran')
  const p = create(g, 'fransofia_ward')
  advance(g.install(create(g, 'palisade'), 'hq'))
  advance(g.makeRun('hq'), (d) => label(d, 'Rez Palisade') ?? label(d, 'Fransofia'))
  assert.equal(p.zone, 'discard')
  assert.equal(g.flags.success, 1)
})
test('NRDB 1150 1151 · Illumination can spend Open Market credits and use a LilyPAD draw on later installs', () => {
  const g = fixture(),
    m = create(g, 'open_market'),
    t = create(g, 'cybertrooper_talut')
  play(g, 'illumination', (d) => label(d, 'Open Market') ?? label(d, 'Talut'))
  assert.equal(m.counters.credit, 5)
  assert.equal(t.zone, 'installed')
  const l = create(g, 'lilypad'),
    b = create(g, 'cleaver'),
    x = create(g, 'unity', 'deck')
  play(g, 'illumination', (d) => label(d, l.card.title) ?? label(d, 'Cleaver') ?? label(d, 'Unity'))
  assert.ok([l, b, x].every((q) => q.zone === 'installed'))
})
test('NRDB 1152 1153 · Ritual draws after paying the basic click', () => {
  for (const n of [4, 1]) {
    const g = fixture(),
      p = create(g, 'ritual')
    pile(g, 'cleaver', 5)
    g.runner.clicks = n
    advance(g['basics']('runner').find((o) => o.card === p.uid)!.exec!())
    assert.equal(g.runner.hand.length, n - 1)
  }
})
test('NRDB 1169 · Top-Down can install the ice drawn by Tranquility after the first install', () => {
  const g = fixture('corp'),
    t = installed(g, 'tranquility_home_grid', 'new')
  g.flags = {}
  const q = create(g, 'palisade', 'deck')
  pile(g, 'hedge_fund')
  pile(g, 'nico_campaign')
  play(
    g,
    'top_down_solutions',
    (d) => label(d, 'Nico') ?? label(d, 'Draw 1') ?? label(d, 'Palisade') ?? label(d, 'Server 1'),
  )
  assert.equal(q.server, t.server)
  assert.equal(q.zone, 'installed')
})
test('NRDB 1181 1182 · Peer Review conceals the install and lets Zwicky draw the card to install first', () => {
  const g = fixture('corp')
  identity(g, 'the_zwicky_group_invisible_hands')
  const a = create(g, 'offworld_office', 'deck')
  create(g, 'palisade')
  create(g, 'hedge_fund')
  play(g, 'peer_review', choose('Offworld'))
  assert.equal(a.zone, 'installed')
  assert.ok(!isVisible('runner', a))
  assert.ok(!g.project('runner').log.some((e) => e.includes(a.card.title)))
})
test('NRDB 1183 1184 1185 · Mitra may pay out alone or swap from Archives with no trash or installation of other ice', () => {
  for (const swap of [true, false]) {
    const g = fixture(),
      p = installed(g, 'mitra_aman', 'hq')
    const inner = installed(g, 'palisade', 'hq'),
      outer = installed(g, 'palisade', 'hq')
    const q = pile(g, 'whitespace', 1, 'discard')[0]
    inRun(g, 'hq', { ice: outer, position: 2, phase: 'approach-ice' })
    advance(g.emit('approachIce', outer), (d) => {
      assert.ok(!d.options.some((o) => o.card === inner.uid))
      return swap ? label(d, 'Whitespace') : undefined
    })
    assert.equal(g.corp.credits, 23)
    assert.equal(p.zone, 'discard')
    assert.deepEqual(g.servers[0].ice, swap ? [inner, q] : [inner, outer])
    assert.equal(g.project('runner').log.find(line => line.startsWith('Corp swaps')), swap ? 'Corp swaps a card in HQ · Mitra Aman' : undefined)
    assert.ok(!outer.marks.trashBatch)
  }
})
test('NRDB 1190 1191 · Charm Offensive trashes a rezzed copy for free, including ice', () => {
  for (const id of ['palisade', 'nico_campaign']) {
    const g = fixture(),
      p = installed(g, id, 'new')
    pile(g, id, 1, 'discard')
    g.runner.credits = cards.charm_offensive.cost!
    play(g, 'charm_offensive', choose(p.card.title))
    assert.equal(g.runner.credits, 0)
    assert.equal(p.zone, 'discard')
  }
})
test('NRDB 1192 1193 1194 1195 · Scrounge installs when affordable even at full memory, then can bottom the newly trashed program', () => {
  for (const cash of [true, false]) {
    const g = fixture()
    for (let i = 0; i < 4; i++) installed(g, 'cleaver')
    const q = pile(g, 'unity', 1, 'discard')[0]
    g.runner.credits = cash ? 10 : 1
    play(g, 'scrounge', (d) => {
      if (d.prompt?.includes('install')) assert.ok(!d.options.some((o) => o.label === 'Decline'))
      if (d.prompt?.includes('bottom')) return 0
    })
    assert.equal(q.zone, cash ? 'installed' : 'deck')
    assert.equal(g.runner.deck.at(-1)!.id, cash ? 'cleaver' : 'unity')
  }
})
test('NRDB 1197 · Banner prohibition leaves Shred available at the next ice', () => {
  const g = fixture()
  const prevent = chooseAbility(installed(g, 'banner'))
  installed(g, 'palisade', 'hq')
  installed(g, 'palisade', 'hq')
  let n = 0
  play(g, 'shred', (d) => {
    if (d.focus?.id === 'shred' && d.side === 'corp') {
      assert.equal(g.flags.encounters, 2)
      n++
      return 1
    }
    if (g.flags.encounters === 1) return prevent(d)
  })
  assert.equal(n, 1)
  assert.equal(g.flags.success, 1)
})
test('NRDB 1206 1210 · Cacophony cannot inspect R&D first and Demolisher does not profit', () => {
  const g = fixture(),
    c = installed(g, 'cacophony')
  installed(g, 'demolisher')
  pile(g, 'hedge_fund', 1, 'hand')
  pile(g, 'palisade', 3)
  c.counters.power = 2
  advance(g.emit('actionEnd'), (d) => {
    assert.ok(!d.options.some((o) => o.id === 'palisade'))
    assert.equal(g.corp.discard.length, 0)
    return 0
  })
  assert.equal(g.corp.discard.length, 3)
  assert.equal(g.runner.credits, 20)
})
test('NRDB 1228 · KPI shuffles from HQ before choosing a distinct second mode', () => {
  const g = fixture('corp')
  const shuffle = create(g, 'hedge_fund')
  const drawn = create(g, 'palisade', 'deck')
  play(g, 'key_performance_indicators', (d) => {
    if (drawn.zone === 'deck') {
      assert.equal(d.options.length, 4)
      return label(d, 'Draw 1')
    }
    if (shuffle.zone === 'hand') return label(d, 'Hedge Fund')
    assert.equal(label(d, 'Draw 1'), undefined)
    return label(d, 'Install ice')
  })
  assert.equal(shuffle.zone, 'deck')
  assert.equal(drawn.zone, 'installed')
})
test('NRDB 1233 1234 · Petty Cash remains playable during the first action on Humanoid Resources, never after an action', () => {
  const g = fixture('corp'),
    p = installed(g, 'humanoid_resources', 'new')
  const q = create(g, 'petty_cash')
  pile(g, 'hedge_fund', 4)
  use(g, p, choose('Petty Cash'))
  assert.equal(q.zone, 'discard')
  assert.equal(g.corp.credits, 26)
  g.flags.acted = 1
  assert.ok(!g.canPlay(q))
})
test('NRDB 1235 1236 · Petty Cash played from Archives is removed directly and counts separately from playing an operation', () => {
  const g = fixture('corp'),
    q = pile(g, 'petty_cash', 1, 'discard')[0]
  installed(g, 'wage_workers', 'new')
  pile(g, 'hedge_fund', 3)
  act(g)
  act(g, 'Play Petty Cash from Archives')
  assert.ok(!g.flags.addedArchives)
  assert.equal(q.zone, 'other')
  assert.ok(!q.marks.resolving)
  act(g, 'Hedge Fund')
  assert.equal(g.flags.distinct, 2)
  assert.equal(g.flags['action:operation'], 1)
})
test('NRDB 1239 · Only a rezzed Mahkota persists for the next asset access', () => {
  for (const active of [true, false]) {
    const g = fixture(),
      a = installed(g, 'nico_campaign', 'new'),
      p = create(g, 'mahkota_langit_grid')
    advance(g.install(p, a.server))
    if (active) advance(g.rez(p))
    inRun(g, a.server!)
    advance(g.access(p), choose('Trash'))
    assert.equal(g.mod('trashCost', a), active ? 2 : 0)
  }
})
test('NRDB 1240 · No rez window between Mahkota refill and Anthill’s start trigger', () => {
  const g = fixture('corp'),
    t = installed(g, 'mahkota_langit_grid', 'new'),
    q = create(g, 'anthill_excavation_contract')
  advance(g.install(q, t.server))
  pile(g, 'hedge_fund', 3)
  t.counters.credit = 0
  g.corp.credits = 1
  act(g, undefined, (d) => {
    if (d.phase === 'start-window') assert.ok(!d.options.some((o) => o.card === q.uid))
    return undefined
  })
  assert.equal(g.corp.hand.length, 1)
  assert.equal(t.counters.credit, 2)
  assert.ok(!q.rezzed)
  advance(g.rez(q))
  assert.ok(q.rezzed)
  assert.equal(q.counters.credit, 8)
})
