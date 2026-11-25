import {
  test,
  assert,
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
  act,
  identity,
} from './actionCases.ts'

test('NRDB 1287 · Moon Pool reveals facedown agendas without flipping Archives for Nurse Hạnh', () => {
  const g = fixture('corp'),
    moon = installed(g, 'moon_pool', 'new')
  installed(g, 'nurse_hanh')
  pile(g, 'cleaver', 4)
  pile(g, 'offworld_office', 2, 'discard')
  use(g, moon, choose('Offworld'))
  assert.equal(g.corp.deck.length, 2)
  assert.equal(g.runner.hand.length, 0)
  pile(g, 'hedge_fund', 2, 'discard')
  advance(g.breach('archives'))
  assert.equal(g.runner.hand.length, 2)
})
test('NRDB 1288 · Bankhar replaces both Stick and Poke and Palisade, without a draw or an end-run effect', () => {
  const g = fixture()
  installed(g, 'stick_and_poke')
  installed(g, 'tsakhia_bankhar_gantulga')
  installed(g, 'palisade', 'hq')
  pile(g, 'sure_gamble', 2, 'hand')
  pile(g, 'cleaver')
  advance(g.emit('turnStart'), choose('HQ'))
  advance(g.makeRun('hq'))
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.deck.length, 1)
  assert.equal(g.flags.success, 1)
})
test('NRDB 1289 1291 1292 · Kompromat remembers initial ice and whether a disappearing remote was successfully attacked', () => {
  for (const mode of ['central', 'early', 'late']) {
    const g = fixture(),
      ice = create(g, 'palisade')
    advance(g.install(ice, mode === 'central' ? 'hq' : 'new'))
    const root = mode === 'late' ? installed(g, 'nico_campaign', ice.server) : undefined
    proxy(g, 'corp', {
      on: {
        runStart: function* (g) {
          yield* g.trash(ice)
        },
        success: function* (g) {
          if (root) yield* g.trash(root)
        },
      },
    })
    play(g, 'kompromat')
    assert.equal(g.corp.badPub, mode === 'early' ? 0 : 1)
  }
})
test('NRDB 1290 1386 · Proprionegation redirects the Kompromat derez and does not cancel the Aircheck follow-up', () => {
  for (const event of ['kompromat', 'aircheck']) {
    const g = fixture(),
      s = installed(g, 'nico_campaign', 'new').server!
    const a = installed(g, 'palisade', 'rd'),
      t = installed(g, 'engram_flush', 'archives')
    const p = create(g, 'proprionegation')
    g.move(p, 'scored')
    p.counters.agenda = 1
    play(g, event, (d) => {
      if (d.prompt?.includes('Derez ice')) {
        assert.ok(!d.options.some((o) => o.card === a.uid))
        return 0
      }
      return label(d, 'Move the run') ?? label(d, 'R&D')
    })
    assert.ok(g.flags['success:archives'])
    assert.ok(a.rezzed)
    if (event === 'kompromat') {
      assert.ok(!t.rezzed)
      assert.equal(g.corp.badPub, 0)
    } else assert.ok(g.flags['ran:' + s])
  }
})
test('NRDB 1298 1299 · Underdome installed after an ice rez still draws before the real discard step', () => {
  const g = fixture(),
    q = create(g, 'palisade')
  advance(g.install(q, 'hq'))
  pile(g, 'sure_gamble', 5, 'hand')
  pile(g, 'cleaver', 2)
  pile(g, 'hedge_fund', 2)
  act(g)
  advance(g.rez(q, Infinity))
  installed(g, 'underdome_irregulars')
  const menu = g['current'].options.findIndex((o) => o.kind === 'end-turn')
  g['next'](menu)
  while (g.active === 'runner' && g['current'].phase !== 'finished') g['next'](0)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(g.runner.discard.length, 2)
})
test('NRDB 1325 1326 · Two scored Word copies coexist and do not displace a third installed copy', () => {
  const g = fixture('corp')
  for (let i = 0; i < 2; i++) {
    const w = installed(g, 'word_on_the_street'),
      a = installed(g, 'offworld_office', 'new')
    a.counters.advancement = 4
    advance(g.score(a))
    assert.ok(g.corp.scored.includes(w))
    assert.equal(w.marks.noForfeit, 1)
  }
  const w = installed(g, 'word_on_the_street')
  assert.equal(w.zone, 'installed')
  assert.equal(g.corp.scored.filter((t) => t.id === w.id).length, 2)
  assert.equal(g.corp.points, 2)
})
test('NRDB 1327 · Baz installs Word from Ob during Azef costs too late to charge, but in time to trigger on an older score', () => {
  for (const older of [true, false]) {
    const g = fixture('corp')
    identity(g, 'ob_superheavy_logistics_extract_export_excel')
    identity(g, 'barry_baz_wong_tri_maf_veteran')
    const target = installed(g, 'nico_campaign', 'new'),
      a = installed(g, 'azef_protocol', 'new')
    a.counters.advancement = 5
    if (older) a.installed--
    const ice = create(g, 'tithe', 'deck'),
      w = create(g, 'word_on_the_street')
    pile(g, 'sure_gamble', 3, 'hand')
    pile(g, 'cleaver')
    advance(g.score(a), (d) => label(d, 'Nico') ?? label(d, 'Tithe') ?? label(d, 'Word on the Street'))
    assert.equal(target.zone, 'discard')
    assert.ok(ice.rezzed)
    assert.equal(a.zone, 'scored')
    assert.equal(w.zone, older ? 'discard' : 'installed')
    assert.equal(g.runner.credits, older ? 22 : 18)
    assert.equal(g.runner.hand.length, older ? 2 : 1)
  }
})
test('NRDB 1341 · Méliès checks HQ after Maintenance Access redirects the approach', () => {
  const g = fixture(),
    p = identity(g, 'melies_u_only_the_brightest')
  p.marks.secret = 1
  const q = create(g, 'hedge_fund', 'deck')
  play(g, 'maintenance_access')
  assert.equal(q.zone, 'hand')
  assert.equal(p.marks.face, 1)
})
test('NRDB 1356 · Cultivate logs the deck choices only to the Corp', () => {
  const g = fixture('corp'),
    a = create(g, 'nico_campaign', 'deck'),
    b = create(g, 'palisade', 'deck')
  play(g, 'cultivate')
  assert.equal(g.corp.discard.filter((x) => !x.faceup).length, 1)
  for (const q of [a, b]) assert.ok(!g.project('runner').log.some((x) => x.includes(q.card.title)))
})
test('NRDB 1357 1358 · Unleash can rez the ice Synapse installed during cost payment and cannot target rezzed ice', () => {
  const g = fixture('corp')
  identity(g, 'synapse_global_faster_than_thought')
  g.runner.tags = 1
  const old = installed(g, 'palisade', 'hq'),
    q = create(g, 'tithe')
  let offered = false
  play(g, 'unleash', (d) => {
    if (d.prompt?.includes('Rez a piece')) {
      offered = true
      assert.equal(q.zone, 'installed')
      assert.ok(!d.options.some((o) => o.card === old.uid))
    }
    return label(d, 'Tithe') ?? label(d, 'Gain 1')
  })
  assert.ok(offered)
  assert.ok(q.rezzed)
  assert.equal(g.corp.credits, 21)
})
test('NRDB 1363 · Scapegoat can remove less than two bad publicity', () => {
  const g = fixture('corp'),
    q = installed(g, 'cleaver')
  g.corp.badPub = 1
  play(g, 'scapegoat', (d) => {
    assert.equal(d.side, 'runner')
    return 0
  })
  assert.equal(g.corp.badPub, 0)
  assert.equal(q.zone, 'installed')
})
test('NRDB 1376 · Baker can redirect to Flagship HQ but loses success and extra accesses', () => {
  const g = fixture(),
    b = installed(g, 'baker')
  installed(g, 'penumbral_toolkit')
  installed(g, 'docklands_pass')
  installed(g, 'flagship', 'hq')
  pile(g, 'hedge_fund', 3, 'hand')
  let n = 0
  use(g, b, (d) => {
    if (d.phase === 'access' && d.focus?.zone === 'hand') n++
    return label(d, 'HQ')
  })
  assert.ok(g.flags['breach:hq'])
  assert.ok(!g.flags.success)
  assert.equal(n, 1)
})
test('NRDB 1377 · Flagship in R&D does not limit an Archives attack with Eru', () => {
  const g = fixture(),
    p = installed(g, 'eru_ayase_pessoa')
  installed(g, 'flagship', 'rd')
  pile(g, 'hedge_fund', 3)
  g.runner.extraPoints = g.runner.points = 3
  let n = 0
  use(g, p, (d) => {
    if (d.phase === 'access' && d.focus?.zone === 'deck') n++
    return undefined
  })
  assert.ok(g.flags['success:archives'])
  assert.equal(n, 2)
})
test('NRDB 1378 · Flagship rezzed mid-breach remembers the ongoing access and prevents all others except itself', () => {
  const g = fixture(),
    t = create(g, 'flagship')
  advance(g.install(t, 'rd'))
  pile(g, 'hedge_fund', 5)
  proxy(g, 'corp', {
    on: {
      access: function* (g, _, q) {
        if (q?.zone === 'deck') yield* g.rez(t)
      },
    },
  })
  const r = inRun(g, 'rd', { extra: 3, successful: true })
  advance(g.breach('rd'), choose('Next card'))
  assert.ok(t.rezzed)
  assert.equal(r.accessed, 2)
  assert.ok(r.successful)
})
test('NRDB 1382 1384 · Cold Site and Reduced Service run fees are due before bad publicity funding', () => {
  for (const id of ['cold_site_server', 'reduced_service']) {
    const g = fixture(),
      t = installed(g, id, 'hq')
    t.counters.power = 1
    g.corp.badPub = 5
    g.runner.credits = 0
    advance(g.makeRun('hq'))
    assert.ok(!g.flags.runs)
    g.runner.credits = g.runFee('hq')
    advance(g.makeRun('hq'))
    assert.ok(g.flags.runs)
    assert.equal(g.runner.credits, 0)
  }
})
test('NRDB 1396 · Transfer of Wealth locks in Corp loss before Reality Plus and the Runner payout', () => {
  const g = fixture()
  identity(g, 'nbn_reality_plus')
  g.corp.credits = 1
  play(g, 'transfer_of_wealth')
  assert.equal(g.corp.credits, 2)
  assert.equal(g.runner.credits, 22)
  assert.equal(g.runner.tags, 1)
})
test('NRDB 1380 · A second trash using hosted credits is safe after paying from the pool for Shackleton on the same run', () => {
  const g = fixture(),
    grid = installed(g, 'shackleton_grid', 'new'),
    a = installed(g, 'nico_campaign', grid.server)
  const p = installed(g, 'penumbral_toolkit')
  g['manualFunding'].runner = true
  advance(g.makeRun(grid.server!), (d) => {
    if (d.prompt === 'Do 4 meat damage?') assert.fail('Shackleton is inactive')
    if (d.prompt?.includes('How many from')) return grid.zone === 'installed' ? d.options.length - 1 : 0
    return label(d, 'Shackleton') ?? label(d, 'Trash ·')
  })
  assert.equal(grid.zone, 'discard')
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.credits, 20 - grid.card.trash!)
  assert.equal(p.counters.credit || 0, Math.max(0, 4 - a.card.trash!))
})
