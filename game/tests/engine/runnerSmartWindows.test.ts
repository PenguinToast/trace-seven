import { advance, assert, chooseAbility, create, fixture, installed, label, pile, test } from '../rulings/actionCases.ts'

test('Flip Switch gets a second jack-out decision only when a rez threatens the Runner', () => {
  for (const id of ['angelique_garza_correa', 'nico_campaign']) {
    const g = fixture()
    const tool = installed(g, 'flip_switch')
    const root = create(g, id)
    advance(g.install(root, 'new', Infinity))
    pile(g, 'sure_gamble', 1, 'hand')
    const windows: string[] = []
    advance(g.makeRun(root.server!), d => {
      if (d.side === 'corp') return label(d, 'Rez ')
      if (d.window || d.phase === 'movement') windows.push(d.window ?? d.phase)
      if (d.window === 'approach-server') {
        assert.ok(root.rezzed)
        return chooseAbility(tool, 'jack-out')(d)
      }
    })
    const danger = id === 'angelique_garza_correa'
    assert.deepEqual(windows, danger ? ['movement', 'approach-server'] : ['movement'])
    assert.equal(tool.zone, danger ? 'discard' : 'installed')
    assert.equal(!!g.flags.success, !danger)
  }
})

test('Stoneship draws before newly rezzed turn-start damage resolves', () => {
  for (const id of ['clearinghouse', 'reaper_function']) {
    const g = fixture('corp')
    const room = installed(g, 'stoneship_chart_room')
    const threat = create(g, id)
    advance(g.install(threat, 'new', Infinity))
    if (id === 'clearinghouse') threat.counters.advancement = 2
    pile(g, 'sure_gamble', 1, 'hand')
    pile(g, 'bravado', 2)
    advance(g.window('start-window'), d => {
      if (d.earlyChoice) return d.options.findIndex(o => o.answer === true)
      if (d.side === 'corp') return label(d, 'Rez ')
      assert.ok(threat.rezzed)
      return chooseAbility(room, 'draw')(d)
    })
    assert.equal(room.zone, 'discard')
    assert.equal(g.runner.hand.length, 3)
    advance(g.emit('turnStart'), d => label(d, 'Yes'))
    assert.equal(threat.zone, 'discard')
    assert.equal(g.runner.hand.length, 1)
  }
})

test('Stoneship charges Time Bomb at the threshold for immediate sabotage', () => {
  for (const power of [1, 2]) {
    const g = fixture()
    const room = installed(g, 'stoneship_chart_room')
    g.flags['success:rd'] = 1
    const bomb = installed(g, 'time_bomb')
    bomb.counters.power = power
    g.flags['success:rd'] = 0
    pile(g, 'hedge_fund', 4)
    advance(g.window('start-window'), d => chooseAbility(room, 'charge')(d) ?? label(d, 'Time Bomb'))
    advance(g.emit('turnStart'))
    assert.equal(room.zone, power === 2 ? 'discard' : 'installed')
    assert.equal(bomb.zone, power === 2 ? 'discard' : 'installed')
    assert.equal(g.corp.deck.length, power === 2 ? 1 : 4)
  }
})

test("Madani can install Cat's Cradle before the Corp decides whether to rez unknown ice", () => {
  for (const id of ['afshar', 'palisade']) {
    const g = fixture()
    const host = installed(g, 'madani')
    const program = create(g, 'cats_cradle')
    g.host(host, program)
    const ice = create(g, id)
    advance(g.install(ice, 'rd', Infinity))
    g.corp.credits = 3
    const run = g.makeRun('rd')
    const install = run.next().value!
    assert.equal(install.side, 'runner')
    assert.equal(install.window, 'approach-ice')
    const pick = run.next(label(install, "Install Cat's Cradle")!).value!
    const corp = run.next(label(pick, "Cat's Cradle")!).value!
    assert.equal(program.zone, 'installed')
    assert.equal(corp.side, 'corp')
    assert.equal(corp.options.some(o => o.kind === 'rez'), id === 'palisade')
  }
})

test('Self-modifying Code can find Pichação before passing unrezzed ice', () => {
  const g = fixture()
  const search = chooseAbility(installed(g, 'self_modifying_code'))
  const [program] = pile(g, 'pichacao')
  const ice = create(g, 'palisade')
  advance(g.install(ice, 'rd', Infinity))
  g.corp.credits = 0
  g.runner.credits = 3
  advance(g.makeRun('rd'), d =>
    search(d) ?? label(d, 'Pichação') ?? label(d, 'Yes') ?? label(d, 'Jack out'))
  assert.equal(program.host, ice)
  assert.equal(g.runner.clicks, 4)
})

test('The early tutor reminder ignores stack contents and does not repeat at every facedown ice', () => {
  for (const id of ['pichacao', 'sure_gamble']) {
    for (const credits of [2, 3]) {
      const g = fixture()
      installed(g, 'self_modifying_code')
      pile(g, id)
      for (let i = 0; i < 2; i++) advance(g.install(create(g, 'palisade'), 'rd', Infinity))
      g.corp.credits = 0
      g.runner.credits = credits
      const decisions: string[] = []
      advance(g.makeRun('rd'), d => {
        if (d.window === 'approach-ice') decisions.push(d.side)
        return undefined
      })
      assert.deepEqual(decisions, credits === 3 ? ['runner', 'corp', 'corp'] : ['corp', 'corp'])
    }
  }
})

test('Declining early setup leaves time to fetch Hush when the Corp reveals Seraph', () => {
  const g = fixture()
  const search = chooseAbility(installed(g, 'self_modifying_code'))
  const [hush] = pile(g, 'hush')
  const ice = create(g, 'seraph')
  advance(g.install(ice, 'rd', Infinity))
  pile(g, 'sure_gamble', 3, 'hand')
  const reveals: boolean[] = []
  advance(g.makeRun('rd'), d => {
    if (d.side === 'corp') return label(d, 'Rez ')
    if (d.window === 'approach-ice') {
      reveals.push(ice.rezzed)
      if (ice.rezzed) return search(d)
    }
    assert.equal(label(d, 'Lose 3 credits'), undefined)
    return label(d, 'Hush')
  })
  assert.deepEqual(reveals, [false, true])
  assert.equal(hush.host, ice)
})

test('Buffer Drive can set up the first DreamNet draw and stays quiet once it has triggered', () => {
  for (const first of [true, false]) {
    const g = fixture()
    installed(g, 'buffer_drive')
    installed(g, 'dreamnet')
    pile(g, 'sure_gamble', 1, 'discard')
    pile(g, 'bravado')
    if (!first) g.flags.success = 1
    let stopped = false
    advance(g.makeRun('archives'), d => {
      if (d.window === 'approach-server' && d.side === 'runner') stopped = true
      if (d.phase === 'movement' && !d.window) return 0
      return label(d, 'Remove Buffer Drive') ?? label(d, 'Sure Gamble')
    })
    assert.equal(stopped, first)
    assert.deepEqual(g.runner.hand.map(p => p.id), first ? ['sure_gamble'] : [])
  }
})

test('Buffer Drive sees a turn-start draw only while Solidarity Badge is charged', () => {
  const g = fixture()
  installed(g, 'buffer_drive')
  const badge = installed(g, 'solidarity_badge')
  pile(g, 'sure_gamble', 1, 'discard')
  assert.equal(g.window('start-window').next().done, true)
  badge.counters.power = 1
  advance(g.window('start-window'), d => label(d, 'Remove Buffer Drive') ?? label(d, 'Sure Gamble') ?? label(d, 'Draw 1'))
  assert.equal(badge.counters.power, 1)
  advance(g.emit('turnStart'), d => label(d, 'Draw 1'))
  assert.deepEqual(g.runner.hand.map(p => p.id), ['sure_gamble'])
})

test("Paule's Café stops only for an install affordable after paying its activation", () => {
  for (const funded of [false, true]) {
    const g = fixture()
    const cafe = installed(g, 'paules_cafe')
    const program = create(g, 'coalescence')
    g.host(cafe, program)
    if (funded) installed(g, 'paladin_poemu').counters.credit = 2
    g.runner.credits = 1
    let stopped = false
    advance(g.makeRun('archives'), d => {
      if (d.window === 'approach-server' && d.side === 'runner') {
        stopped = true
        return label(d, 'Install Coalescence')
      }
    })
    assert.equal(stopped, funded)
    assert.equal(g.runner.credits, funded ? 0 : 1)
    assert.equal(program.zone, funded ? 'installed' : 'hosted')
  }
})
