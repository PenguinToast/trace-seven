import {
  test,
  assert,
  cards,
  registry,
  fixture,
  create,
  advance,
  installed,
  label,
  choose,
  play,
  pile,
  inRun,
  proxy,
  use,
  identity,
} from './actionCases.ts'
import { standIn } from './corpRulingsHelpers.ts'

test('NRDB 360 405 · Isolation pays from a resource still available for its simultaneous trash cost (Dadiana fixture)', () => {
  const g = fixture(),
    maemi = installed(g, 'mystic_maemi')
  maemi.counters.credit = 2
  g.runner.credits = 0
  play(g, 'isolation')
  assert.equal(maemi.zone, 'discard')
  assert.equal(g.runner.credits, 7)
  // Dadiana-equivalent check at the first reaction after the price drops the pool to zero.
  const other = installed(g, 'daily_casts')
  other.id = 'test:dadiana'
  registry[other.id] = {
    on: {
      played: function* (g, p) {
        if (!g.runner.credits) yield* g.damage(3, 'meat', p)
      },
    },
  }
  g.runner.credits = 2
  play(g, 'isolation')
  assert.equal(other.zone, 'discard')
  assert.equal(g.runner.credits, 7)
})
test('NRDB 363 · Climactic Showdown needs ice and benefits the next HQ or R&D breach only', () => {
  const g = fixture()
  installed(g, 'climactic_showdown')
  advance(g.emit('turnStart'))
  assert.ok(!g.flags.nextMainAccess)
  installed(g, 'climactic_showdown')
  installed(g, 'palisade', 'archives')
  advance(g.emit('turnStart'))
  const r = inRun(g)
  pile(g, 'hedge_fund', 4, 'hand')
  pile(g, 'hedge_fund', 4)
  advance(g.breach('archives'))
  assert.equal(g.project('runner').choices?.[0].value, 'HQ or R&D')
  advance(g.breach('hq'))
  assert.equal(g.project('runner').choices, undefined)
  assert.equal(r.accessed, 3)
  advance(g.breach('rd'))
  assert.equal(r.accessed, 4)
})
test('NRDB 364 · Fencer can fund a program in a forced encounter after success (forced encounter fixture)', () => {
  const g = fixture(),
    f = installed(g, 'fencer_fueno'),
    b = installed(g, 'cleaver'),
    r = inRun(g)
  f.counters.credit = 2
  g.runner.credits = 0
  assert.equal(g.money('runner', 'ability', b), 0)
  r.successful = true
  r.phase = 'encounter-ice'
  advance(g.fund('runner', 2, { purpose: 'ability', target: b }))
  assert.equal(f.counters.credit, 0)
})
test('NRDB 365 · An empty R&D cannot pay to stop The Nihilist draw', () => {
  const g = fixture(),
    p = installed(g, 'the_nihilist')
  p.counters.virus = 2
  pile(g, 'sure_gamble', 2)
  advance(g.emit('turnStart'))
  assert.equal(g.runner.hand.length, 2)
})
test('NRDB 366 394 442 · Taka and SYNC tags can be avoided but a Drop Rates tag is a cost (tag avoidance fixture)', () => {
  const g = fixture(),
    p = installed(g, 'trickster_taka')
  proxy(g, 'runner', {
    on: {
      beforeTag: function* (g) {
        g.flags.incomingTags = 0
      },
    },
  })
  p.counters.credit = 3
  advance(g.emit('turnEnd'))
  assert.equal(p.zone, 'installed')
  play(g, 'sync_rerouting')
  advance(g.makeRun('rd'), choose('No'))
  assert.equal(g.runner.tags, 0)
  const q = installed(g, 'increased_drop_rates', 'hq')
  advance(registry[q.id].access!(g, q), choose('No'))
  assert.equal(g.runner.tags, 0)
  g.corp.badPub = 1
  advance(registry[q.id].access!(g, q))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.badPub, 1)
})
test('NRDB 367 · Backup Plan cannot bypass a replacement copy of the same ice', () => {
  const g = fixture(),
    t = installed(g, 'palisade', 'hq')
  proxy(g, 'corp', {
    on: {
      // Replace the ice before the Runner's run-end reactions.
      encounterEnd: function* (g) {
        if (g.flags.runs === 1) {
          yield* g.trash(t)
          yield* g.install(t, 'hq')
          yield* g.rez(t)
        }
      },
    },
  })
  play(g, 'always_have_a_backup_plan')
  assert.equal(g.flags.runs, 2)
  assert.equal(g.flags.encounters, 2)
  assert.ok(!g.flags.success)
})
test('NRDB 372 1251 1252 · Baklan is encounter-only, takes the tag even below strength and leaves no rez window', () => {
  for (const strong of [true, false]) {
    const g = fixture(),
      p = installed(g, 'baklan_bochkin'),
      t = installed(g, 'palisade', 'hq')
    p.counters.power = 6
    assert.equal(registry[p.id].abilities!(g, p, 'runner', 'action').length, 0)
    advance(g.makeRun('hq'), (d) => {
      if (p.zone === 'discard') assert.ok(!d.options.some((o) => o.kind === 'rez' && o.card === t.uid))
      if (d.prompt?.includes('power counters')) return strong ? 0 : d.options.length - 1
      const use = d.options.findIndex(o => o.kind === 'ability' && o.card === p.uid)
      if (use >= 0) return use
    })
    assert.equal(g.runner.tags, 1)
    assert.equal(t.rezzed, !strong)
  }
})
test('NRDB 373 499 500 · Class Act sees the modified basic draw size and its late draw can exceed hand size', () => {
  const g = fixture(),
    p = installed(g, 'the_class_act')
  installed(g, 'verbal_plasticity')
  pile(g, 'sure_gamble', 8)
  let options = 0
  advance(g['basics']('runner').find((o) => o.kind === 'draw')!.exec!(), (d) => {
    options = d.options.length
    return 0
  })
  assert.equal(options, 3)
  assert.equal(g.runner.hand.length, 2)
  advance(g.emit('turnEnd'))
  assert.equal(g.runner.hand.length, 6)
  advance(g.trash(p))
  advance(g.emit('turnEnd'))
  assert.equal(g.runner.hand.length, 6)
  installed(g, 'the_class_act')
  advance(g.emit('turnEnd'))
  assert.equal(g.runner.hand.length, 8)
})
test('NRDB 375 · Khusyuk reveals but cannot access set-aside cards through a self-only access restriction (Ash fixture)', () => {
  const g = fixture()
  installed(g, 'cleaver')
  installed(g, 'adrian_seis', 'rd')
  const agenda = create(g, 'offworld_office', 'deck')
  play(g, 'khusyuk', (d) => (d.options[0]?.pickPurpose === 'psiBid' && d.side === 'corp' ? 1 : undefined))
  for (const side of ['corp', 'runner'] as const)
    assert.ok(g.project(side).log.some((e) => e.includes(agenda.card.title)))
  assert.ok(!g.flags.accessed)
  assert.equal(agenda.zone, 'deck')
})
test('NRDB 379 399 · Direct Access removes a remote-run identity restriction only during the event (Replicating Perfection fixture)', () => {
  const g = fixture(),
    remote = installed(g, 'nico_campaign', 'new').server!
  proxy(g, 'corp', { runCost: (_, __, site) => (site === remote ? 99 : 0) })
  assert.equal(g.runFee(remote), 99)
  play(g, 'direct_access', choose('Server 1'))
  assert.equal(g.flags['success:' + remote], 1)
  assert.equal(g.runFee(remote), 99)
})
test('NRDB 380 · Rejig checks memory before the incoming console replaces the old one (Astrolabe fixture)', () => {
  const g = fixture()
  installed(g, 'pennyshaver')
  for (let i = 0; i < 5; i++) installed(g, 'cleaver')
  const q = create(g, 'demolisher')
  play(g, 'rejig', choose('Demolisher'))
  assert.equal(q.zone, 'installed')
  assert.equal(g.memory(), 4)
  assert.equal(g.runner.discard.filter((x) => x.id === 'cleaver').length, 1)
})
test('NRDB 381 · Whistleblower steals before any access trigger and ignores additional costs', () => {
  const g = fixture()
  installed(g, 'whistleblower')
  const t = create(g, 'bellona')
  g.runner.credits = 0
  proxy(g, 'corp', {
    on: {
      access: function* () {
        assert.fail('access trigger')
      },
    },
  })
  advance(g.makeRun('hq'), choose('Bellona'))
  assert.ok(g.runner.scored.includes(t))
})
test('NRDB 386 · Fully Operational counts defended occupied remotes after the first choice, then locks the count (install-on-draw fixture)', t => {
  const g = fixture('corp')
  const remotes = [installed(g, 'nico_campaign', 'new'), installed(g, 'nico_campaign', 'new')]
  pile(g, 'hedge_fund', 6)
  let n = 0
  standIn(t, g.corp.identity, {
    on: {
      beforeDraw: function* () {
        const remote = remotes[n++]
        if (remote) yield* g.install(create(g, 'palisade'), remote.server)
      },
    },
  })
  play(g, 'fully_operational', d => {
    if (d.effectChoices) {
      assert.equal(d.effectChoices.limit, n ? 2 : undefined)
      assert.equal(d.effectChoices.rows.find(r => r.mode === 'draw-2-cards')?.taken, n)
    }
    return label(d, 'Draw 2')
  })
  assert.equal(n, 2)
  assert.equal(g.corp.hand.length, 4)
  for (const side of ['corp', 'runner'] as const) {
    const log = g.project(side).log.filter(line => line.includes('Fully Operational'))
    assert.deepEqual(log.slice(1), [
      'corp draws 2 cards · Fully Operational',
      'Fully Operational · 1 repeat',
      'corp draws 2 cards · Fully Operational',
    ])
  }
})
test('NRDB 391 · Complete Image waits for the damage-triggered draw before naming a second target (I’ve Had Worse fixture)', () => {
  const g = fixture('corp')
  g.runner.points = 3
  g.flags.lastSuccess = 1
  create(g, 'steelskin_scarring')
  pile(g, 'sure_gamble', 2)
  let n = 0
  play(g, 'complete_image', (d) => {
    if (d.prompt === 'Name a card') {
      if (n++) assert.equal(g.runner.hand.length, 2)
      return label(d, 'Steelskin Scarring')
    }
  })
  assert.equal(n, 2)
  assert.equal(g.runner.hand.length, 1)
})
test('NRDB 392 407 · Letheia forces a second pass but Bravado counts each unrezzed ice only once', () => {
  const g = fixture(),
    q = installed(g, 'letheia_nisei', 'hq')
  advance(g.install(create(g, 'palisade'), 'hq'))
  let passed = 0
  proxy(g, 'runner', {
    on: {
      passIce: function* () {
        passed++
      },
    },
  })
  const event = play(g, 'bravado', (d) => {
    if (d.options[0]?.pickPurpose === 'psiBid') return d.side === 'corp' ? 1 : 0
    if (d.options[0]?.pickPurpose === 'jackOut') return 1
  })
  assert.equal(passed, 2)
  assert.equal(q.zone, 'discard')
  assert.ok(g.project('runner').log.includes('Runner moves to the outermost position of HQ · Letheia Nisei'))
  assert.equal(g.runner.credits, 20 - event.card.cost! + 7)
})
test('NRDB 401 · Moshing cannot be its own additional cost', () => {
  const g = fixture(),
    m = create(g, 'moshing')
  pile(g, 'sure_gamble', 2, 'hand')
  assert.equal(g.canPlay(m), false)
  create(g, 'cleaver')
  pile(g, 'sure_gamble', 3)
  advance(g.play(m), (d) => {
    assert.ok(!d.options.some((o) => o.card === m.uid))
    return 0
  })
  assert.equal(g.runner.discard.length, 4)
  assert.equal(g.runner.hand.length, 3)
})
test('NRDB 406 · Keiko is inactive when a companion pays its install cost', () => {
  const g = fixture(),
    p = installed(g, 'paladin_poemu')
  p.counters.credit = 1
  g.runner.credits = 2
  advance(g.install(create(g, 'keiko')))
  assert.equal(g.runner.credits, 0)
  assert.equal(p.counters.credit, 0)
})
test('NRDB 414 · Mandatory hardware resolution is not use, but spending its hosted credits is (Cyberfeeder fixture)', () => {
  const g = fixture(),
    p = installed(g, 'the_back')
  const h = installed(g, 'touchstone')
  h.counters.credit = 1
  installed(g, 'pennyshaver')
  advance(g.makeRun('hq'))
  assert.ok(!p.counters.power)
  inRun(g)
  advance(g.fund('runner', 1))
  advance(g.emit('afterPayment'))
  assert.equal(p.counters.power, 1)
})
test('NRDB 415 · Harmony can replenish an empty stack and always removes itself', () => {
  const g = fixture()
  pile(g, 'cleaver', 2, 'discard')
  const p = play(g, 'harmony_ar_therapy', choose('Cleaver'))
  assert.equal(g.runner.deck.length, 1)
  assert.equal(p.zone, 'other')
  assert.ok(!g.activeCards().includes(p))
})
test('NRDB 420 · Talut remembers AI status at install (Adjusted Matrix fixture)', () => {
  const g = fixture()
  installed(g, 'cybertrooper_talut')
  const p = installed(g, 'cleaver')
  p.card = { ...p.card, subtypes: [...p.card.subtypes, 'ai'] }
  assert.equal(g.strength(p), p.card.strength! + 2)
})
test('NRDB 421 · Café discounts unique connections, not singleton copies of nonunique connections', () => {
  const g = fixture(),
    c = installed(g, 'paules_cafe')
  const unique = installed(g, 'cybertrooper_talut'),
    non = installed(g, 'smartware_distributor')
  assert.ok(!non.card.unique)
  assert.ok(unique.card.unique)
  const p = create(g, 'carmen')
  g.host(c, p)
  use(g, c)
  assert.equal(g.runner.credits, 20 - 1 - 5 + 1)
  assert.equal(p.zone, 'installed')
})
test('NRDB 423 · DreamNet pays a digital identity even with an empty stack (digital identity fixture)', () => {
  const g = fixture()
  installed(g, 'dreamnet')
  g.runner.identity.card = { ...g.runner.identity.card, subtypes: ['digital'] }
  advance(g.makeRun('rd'))
  assert.equal(g.runner.credits, 21)
})
test('NRDB 429 · NEXT Activation Command prevents bioroid and identity breaks (Quetzal fixture)', () => {
  const g = fixture()
  play(g, 'next_activation_command')
  const t = installed(g, 'bran_1_0', 'hq'),
    r = inRun(g, 'hq', { ice: t, subs: g.subs(t).map((s) => ({ ...s, fired: false, broken: false })) })
  for (const p of [t, g.runner.identity]) advance(g.breakSubs(p, 1))
  assert.equal(
    r.subs.some((s) => s.broken),
    false,
  )
})
test('NRDB 430 437 1104 1348 · Remote-only grids cannot install in centrals, and Tranquility counts per server', () => {
  const g = fixture('corp')
  for (const id of ['la_costa_grid', 'tranquility_home_grid']) {
    const q = create(g, id)
    advance(g.install(q, 'hq'))
    assert.equal(q.zone, 'hand')
  }
  const t = installed(g, 'tranquility_home_grid', 'new'),
    a = g.servers.at(-1)!
  assert.equal(g.corp.credits, 20)
  const b = installed(g, 'palisade', 'new').server!
  g.flags = {}
  installed(g, 'nico_campaign', a.id)
  assert.equal(g.corp.credits, 22)
  a.root.splice(a.root.indexOf(t), 1)
  g.servers.at(-1)!.root.push(t)
  t.server = b
  installed(g, 'nico_campaign', b)
  assert.equal(g.corp.credits, 24)
})
test('NRDB 435 · Hyoubu ends a successful run before breach on the final server (Sneakdoor fixture)', () => {
  const g = fixture()
  play(g, 'hyoubu_precog_manifold')
  play(g, 'maintenance_access', (d) => (d.options[0]?.pickPurpose === 'psiBid' && d.side === 'corp' ? 1 : undefined))
  assert.ok(g.project('runner').log.includes('Run redirected to HQ · Maintenance Access'))
  assert.equal(g.flags['success:hq'], 1)
  assert.ok(!g.flags['breach:hq'])
})
test('NRDB 436 · Kakurenbo obscures formerly distinguishable Archives cards', () => {
  const g = fixture('corp'),
    t = pile(g, 'hedge_fund', 1, 'discard')[0]
  t.faceup = true
  const before = t.uid
  play(g, 'kakurenbo')
  assert.ok(!t.faceup)
  assert.notEqual(t.uid, before)
})
test('NRDB 441 · DRM requires a previous Runner turn with no successful HQ run', () => {
  const g = fixture('corp'),
    q = create(g, 'digital_rights_management')
  g.serial = 1
  assert.equal(g.canPlay(q), false)
  g.serial = 3
  assert.equal(g.canPlay(q), true)
  g.flags.lastHQ = 1
  assert.equal(g.canPlay(q), false)
})
test('NRDB 449 · Cayambe places advancement on non-advanceable ice and taxes that ice once (Border Control fixture)', () => {
  const g = fixture('corp'),
    t = installed(g, 'palisade', 'hq')
  installed(g, 'cayambe_grid', 'hq')
  advance(g.emit('turnStart'))
  assert.equal(t.counters.advancement, 1)
  t.counters.advancement++
  inRun(g)
  advance(g.emit('approachServer'))
  assert.equal(g.runner.credits, 18)
})
test('NRDB 451 · NAPD Cordon and Bellona impose one combined 13-credit demand', () => {
  const g = fixture()
  identity(g, 'gamenet_where_dreams_are_real')
  play(g, 'napd_cordon')
  const q = installed(g, 'bellona', 'new')
  q.counters.advancement = 2
  const before = g.corp.credits
  advance(g.makeRun(q.server!), choose('Steal'))
  assert.equal(g.runner.credits, 7)
  assert.equal(g.corp.credits, before + 1)
})
test('NRDB 468 · Tread Lightly adds its tax before flooring the final rez price (Asteroid Belt fixture)', () => {
  const g = fixture(),
    t = create(g, 'palisade')
  advance(g.install(t, 'hq'))
  proxy(g, 'corp', { mod: { rezCost: () => -t.card.cost! - 3 } })
  g.corp.credits = 0
  play(g, 'tread_lightly', choose('Rez'))
  assert.ok(t.rezzed)
})
test('NRDB 476 · Cookbook can resolve first so the install check on Tranquilizer sees three counters (Hivemind fixture)', () => {
  for (const cookFirst of [true, false]) {
    const g = fixture(),
      ice = installed(g, 'palisade', 'hq')
    installed(g, 'cookbook')
    // Supply the same extra virus count as a hosted counter on Hivemind.
    const q = create(g, 'tranquilizer')
    q.counters.virus = 1
    advance(g.install(q), choose(cookFirst ? 'Cookbook' : 'Tranquilizer'))
    assert.equal(q.counters.virus, 3)
    assert.equal(!ice.rezzed, cookFirst)
  }
})
test('NRDB 478 511 1243 · Red Team uses the declared server, Manegarm the server approached (Omar fixture)', () => {
  for (const site of ['archives', 'hq']) {
    const g = fixture(),
      p = installed(g, 'red_team')
    installed(g, 'manegarm_skunkworks', site)
    play(g, 'maintenance_access')
    assert.equal(!!g.flags.success, site === 'archives')
    assert.ok(g.flags['ran:archives'])
    assert.ok(!g.flags['ran:hq'])
    use(g, p, (d) => {
      if (d.options.some((o) => o.label === 'HQ')) assert.ok(!d.options.some((o) => o.label === 'Archives'))
      return label(d, 'HQ')
    })
    assert.ok(g.flags['ran:hq'])
  }
  // Omar changes server only after the approach, unlike Maintenance Access.
  const g = fixture()
  installed(g, 'manegarm_skunkworks', 'rd')
  proxy(g, 'runner', {
    on: {
      approachServer: function* (g) {
        g.run!.server = 'rd'
      },
    },
  })
  advance(g.makeRun('archives'))
  assert.ok(g.flags['success:rd'])
})
test('NRDB 487 · Pantograph installation cannot retroactively trigger Mystic Maemi', () => {
  for (const score of [true, false]) {
    const g = fixture()
    installed(g, 'pantograph')
    const q = create(g, 'mystic_maemi'),
      a = installed(g, 'offworld_office', 'new')
    a.counters.advancement = 4
    advance(score ? g.score(a) : g.access(a), choose('Mystic Maemi'))
    assert.equal(q.zone, 'installed')
    assert.ok(!q.counters.credit)
  }
})
test('NRDB 493 494 585 · Jailbreak draws before breach only on success and is unavailable to heap recursion (Crisium and Steve fixture)', () => {
  for (const suppressed of [false, true]) {
    const g = fixture()
    pile(g, 'sure_gamble')
    pile(g, 'hedge_fund', 2, 'hand')
    proxy(g, 'corp', {
      mod: { noSuccess: () => +suppressed },
      on: {
        success: function* (g) {
          assert.ok(g.runner.other.some((p) => p.id === 'jailbreak'))
          assert.ok(!g.runner.discard.length)
          assert.equal(g.runner.hand.length, 1)
        },
        runEnd: function* (g) {
          assert.equal(g.run!.accessed, suppressed ? 1 : 2)
        },
      },
    })
    play(g, 'jailbreak')
    assert.equal(g.runner.hand.length, +!suppressed)
  }
})
test('NRDB 525 547 · Malapert checks original server and Neurospike remembers printed points after forfeiture', () => {
  const g = fixture('corp'),
    t = installed(g, 'malapert_data_vault', 'new'),
    a = installed(g, 'offworld_office', t.server)
  const q = create(g, 'hedge_fund', 'deck')
  a.counters.advancement = 4
  advance(g.score(a), choose('Hedge Fund'))
  assert.equal(q.zone, 'hand')
  g.move(a, 'other')
  pile(g, 'sure_gamble', 5, 'hand')
  play(g, 'neurospike')
  assert.equal(g.runner.hand.length, 5 - a.card.points!)
})
test('NRDB 529 · Public Trail fires Reality Plus when it gives the Runner a tag', () => {
  const g = fixture('corp')
  g.flags.lastSuccess = 1
  g.corp.identity.id = 'nbn_reality_plus'
  const p = play(g, 'public_trail')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 22 - p.card.cost!)
})
test('NRDB 537 · Tagged Planogram chooses one or both and their ordering before drawing', () => {
  for (const drawFirst of [false, true]) {
    const g = fixture('corp')
    g.runner.tags = 1
    pile(g, 'hedge_fund', 3)
    proxy(g, 'corp', {
      on: {
        beforeDraw: function* (g) {
          assert.equal(g.corp.credits, 20 - cards.predictive_planogram.cost! + (drawFirst ? 0 : 3))
        },
      },
    })
    play(g, 'predictive_planogram', (d) => {
      assert.equal(d.options.length, 4)
      return drawFirst ? 3 : 2
    })
    assert.equal(g.corp.hand.length, 3)
    assert.equal(g.corp.credits, 23 - cards.predictive_planogram.cost!)
  }
})
test('NRDB 553 · Whitespace credit loss leaves Penumbral hosted credits untouched', () => {
  const g = fixture(),
    p = installed(g, 'penumbral_toolkit')
  installed(g, 'whitespace', 'hq')
  g.runner.credits = 2
  advance(g.makeRun('hq'))
  assert.equal(g.runner.credits, 0)
  assert.equal(p.counters.credit, 4)
})
