import test from 'node:test'
import assert from 'node:assert/strict'
import { add, exercise, install, live, pass, pick } from '../rulings/corpRulingsHelpers.ts'
import { runner } from './auditEventFixture.ts'

test('Drive By exposes any remote root card but trashes only assets and upgrades', () => {
  for (const id of ['project_atlas', 'pad_campaign', 'crisium_grid']) {
    const g = runner()
    const roots = ['project_atlas', 'pad_campaign', 'crisium_grid'].map(t => install(g, t, 'new'))
    const target = roots.find(t => t.id === id)!
    const central = install(g, 'crisium_grid', 'rd')
    const ice = install(g, 'ice_wall', target.server)
    exercise(g.play(add(g, 'drive_by')), d => {
      assert.ok(!d.options.some(o => o.card === central.uid || o.card === ice.uid))
      assert.ok(!d.options.some(o => o.id))
      return pick(d, target)
    })
    assert.ok(g.project('runner').events!.some(e => e.kind === 'reveal' && e.ids?.includes(id)))
    for (const t of roots) assert.equal(t.zone, t === target && id !== 'project_atlas' ? 'discard' : 'installed')
  }
})

test('Preventing exposure also prevents the Drive By trash', () => {
  const g = runner()
  const source = live(g, 'zaibatsu_loyalty', 'new')
  const trap = install(g, 'project_junebug', 'new')
  exercise(g.play(add(g, 'drive_by')), d => pick(d, trap, /Trash/))
  assert.equal(source.zone, 'discard')
  assert.equal(trap.zone, 'installed')
  assert.ok(!g.project('runner').events!.some(e => e.kind === 'reveal' && e.ids?.includes(trap.id)))
})

test('Pinhole Threading protects an agenda even from Imp while allowing a different root card to be trashed', () => {
  for (const protect of [false, true]) {
    const g = runner(),
      imp = install(g, 'imp')
    const agenda = install(g, 'project_atlas', 'new'),
      asset = install(g, 'pad_campaign', 'new')
    const ignored = install(g, 'crisium_grid', 'hq')
    const target = protect ? agenda : asset
    exercise(g.play(add(g, 'pinhole_threading')), d => {
      if (d.phase === 'choice' && d.options.some(o => o.card === target.uid)) {
        assert.ok(!d.options.some(o => o.id || o.card === ignored.uid))
        return pick(d, target)
      }
      const useImp = d.options.findIndex(o => o.accessSource === 'imp')
      if (useImp >= 0) return useImp
      return pass(d)
    })
    assert.equal(agenda.zone, 'installed')
    assert.equal(asset.zone, protect ? 'installed' : 'discard')
    assert.equal(imp.counters.virus, protect ? 2 : 1)
    assert.equal(g.runner.points, 0)
    if (protect) {
      exercise(g.makeRun(agenda.server!), pass)
      assert.equal(agenda.zone, 'scored')
    }
  }
})

test('Bravado pays for ice passed on the chosen server and the base reward even if stopped', () => {
  for (const passBoth of [false, true]) {
    const g = runner(),
      p = add(g, 'bravado'),
      agenda = add(g, 'project_atlas', 'deck')
    live(g, 'ice_wall', 'hq')
    install(g, 'ice_wall', 'rd')
    install(g, 'ice_wall', 'rd')
    exercise(g.play(p), d => {
      if (d.options.some(o => o.label === 'HQ')) {
        assert.ok(!d.options.some(o => o.label === 'Archives'))
        return pick(d, passBoth ? 'R&D' : 'HQ')
      }
      return pass(d)
    })
    assert.equal(g.runner.credits, 30 - p.card.cost! + (passBoth ? 8 : 6))
    assert.equal(agenda.zone, passBoth ? 'scored' : 'deck')
  }
})

test('Bravado pays no base reward if there is no protected server to run', () => {
  const g = runner()
  const p = add(g, 'bravado')
  exercise(g.play(p), pass)
  assert.ok(!g.flags.runs)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

test('Khusyuk counts matching printed costs across the rig but stops at six cards', () => {
  const g = runner()
  for (let i = 0; i < 3; i++) {
    install(g, 'daily_casts')
    install(g, 'dyson_mem_chip')
  }
  install(g, 'cleaver')
  const seventh = add(g, 'project_atlas', 'deck')
  const sixth = add(g, 'hostile_takeover', 'deck')
  for (let i = 0; i < 5; i++) add(g, 'hedge_fund', 'deck')
  exercise(g.play(add(g, 'khusyuk')), d => {
    if (d.phase === 'choice' && d.options.some(o => o.card === sixth.uid)) {
      assert.equal(d.options.length, 6)
      assert.ok(!d.options.some(o => o.card === seventh.uid))
      return pick(d, sixth)
    }
    return pass(d)
  })
  assert.equal(sixth.zone, 'scored')
  assert.equal(seventh.zone, 'deck')
  assert.equal(g.runner.points, 1)
})

for (const site of ['hq', 'rd']) {
  const server = site === 'hq' ? 'HQ' : 'R&D'
  test('Aircheck trashes from ' + server + ' with hosted credits and then runs the remote', () => {
    const g = runner()
    const hq = add(g, 'pad_campaign')
    const rd = add(g, 'pad_campaign', 'deck')
    const agenda = install(g, 'project_atlas', 'new')
    const event = add(g, 'aircheck')
    exercise(g.play(event), d => {
      if (d.options.some(o => o.mode === site)) return d.options.findIndex(o => o.mode === site)
      if (d.focus === event && d.options.some(o => o.answer)) return d.options.findIndex(o => o.answer)
      if (d.phase === 'access') return pick(d, /Trash/)
      return pass(d)
    })
    assert.equal(hq.zone, site === 'hq' ? 'discard' : 'hand')
    assert.equal(rd.zone, site === 'rd' ? 'discard' : 'deck')
    assert.equal(g.runner.credits, 30 - event.card.cost!)
    assert.equal(agenda.zone, 'scored')
    assert.equal(g.flags.runs, 2)
  })

  test('Demolition Run can trash an operation from ' + server + ' with no credits remaining', () => {
    const g = runner()
    const hq = add(g, 'hedge_fund')
    const rd = add(g, 'hedge_fund', 'deck')
    const event = add(g, 'demolition_run')
    g.runner.credits = event.card.cost!
    exercise(g.play(event), d => {
      const action = d.options.findIndex(o => o.mode === site || o.accessSource === event.id)
      return action >= 0 ? action : pass(d)
    })
    assert.equal(hq.zone, site === 'hq' ? 'discard' : 'hand')
    assert.equal(rd.zone, site === 'rd' ? 'discard' : 'deck')
    assert.equal(g.runner.credits, 0)
  })

  test('Jailbreak draws one and takes both agendas from ' + server, () => {
    const g = runner()
    const hq = [add(g, 'hostile_takeover'), add(g, 'hostile_takeover')]
    const rd = [add(g, 'project_atlas', 'deck'), add(g, 'project_atlas', 'deck')]
    const draw = g.runner.deck[0]
    exercise(g.play(add(g, 'jailbreak')), d =>
      d.options.some(o => o.mode === site) ? d.options.findIndex(o => o.mode === site) : pass(d),
    )
    assert.deepEqual(g.runner.hand, [draw])
    assert.ok(hq.every(a => a.zone === (site === 'hq' ? 'scored' : 'hand')))
    assert.ok(rd.every(a => a.zone === (site === 'rd' ? 'scored' : 'deck')))
    assert.equal(g.runner.points, site === 'hq' ? 2 : 4)
  })

  test('Take a Dive on ' + server + ' only gives bad publicity if a subroutine resolved there', () => {
    const g = runner()
    live(g, 'pop_up_window', 'rd')
    const p = add(g, 'take_a_dive')
    exercise(g.play(p), d =>
      d.options.some(o => o.mode === site) ? d.options.findIndex(o => o.mode === site) : pass(d),
    )
    assert.equal(g.flags['success:' + site], 1)
    assert.equal(g.corp.badPub, site === 'rd' ? 1 : 0)
    assert.ok(p.marks.removed)
  })
}

test('Because I Can shuffles the chosen remote root and leaves the other intact', () => {
  const g = runner()
  const leave = install(g, 'pad_campaign', 'new')
  const target = install(g, 'project_atlas', 'new')
  const upgrade = install(g, 'crisium_grid', target.server)
  const site = target.server!
  exercise(g.play(add(g, 'because_i_can')), d => {
    const choice = d.options.findIndex(o => o.mode === site || o.answer === true)
    return choice >= 0 ? choice : pass(d)
  })
  assert.equal(target.zone, 'deck')
  assert.equal(upgrade.zone, 'deck')
  assert.equal(leave.zone, 'installed')
  assert.equal(g.runner.points, 0)
})

for (const id of ['blackmail', 'high_stakes_job']) {
  test(id + ' can reach the agenda on R&D instead of the one on HQ', () => {
    const g = runner()
    const leave = add(g, 'project_atlas')
    const target = add(g, 'hostile_takeover', 'deck')
    const wall = install(g, 'ice_wall', 'rd')
    install(g, 'ice_wall', 'hq')
    if (id === 'blackmail') exercise(g.badPublicity(1))
    const event = add(g, id)
    exercise(g.play(event), d => {
      if (id === 'blackmail' && g.run) assert.ok(!d.options.some(o => o.kind === 'rez'))
      return d.options.some(o => o.mode === 'rd') ? pick(d, 'R&D') : pass(d)
    })
    assert.equal(target.zone, 'scored')
    assert.equal(leave.zone, 'hand')
    assert.ok(!wall.rezzed)
    assert.equal(g.runner.credits, 30 - event.card.cost! + (id === 'high_stakes_job' ? 12 : 0))
  })
}

test('Running Interference doubles the price actually paid to rez the approached ice', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'rd')
  const leave = install(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'running_interference')), d => {
    const choice = d.options.findIndex(o => o.mode === 'rd' || o.kind === 'rez')
    return choice >= 0 ? choice : pass(d)
  })
  assert.ok(wall.rezzed)
  assert.ok(!leave.rezzed)
  assert.equal(g.corp.credits, 28)
})

test('Kompromat can derez only ice protecting the chosen server', () => {
  const g = runner()
  const target = live(g, 'pop_up_window', 'rd')
  const leave = live(g, 'pop_up_window', 'hq')
  const event = add(g, 'kompromat')
  exercise(g.play(event), d => {
    const choice = d.options.findIndex(o => o.mode === 'rd' || (d.focus === event && o.card === target.uid))
    return choice >= 0 ? choice : pass(d)
  })
  assert.ok(!target.rezzed)
  assert.ok(leave.rezzed)
  assert.equal(g.corp.badPub, 0)
  assert.ok(event.marks.removed)
})

test('Spot the Prey can expose a remote card and then steal from HQ instead', () => {
  const g = runner()
  const exposed = install(g, 'pad_campaign', 'new')
  const agenda = add(g, 'project_atlas')
  exercise(g.play(add(g, 'spot_the_prey')), d =>
    d.phase === 'choice' ? pick(d, exposed, 'HQ') : pass(d),
  )
  assert.equal(agenda.zone, 'scored')
  assert.equal(exposed.zone, 'installed')
  assert.ok(g.project('runner').events!.some(e => e.kind === 'reveal' && e.ids?.includes(exposed.id)))
})

test('Front Company blocks Bravado on the only iced remote until the first central run', () => {
  const g = runner()
  g.active = 'corp'
  live(g, 'front_company', 'new')
  const agenda = install(g, 'project_atlas', 'new')
  install(g, 'ice_wall', agenda.server)
  g.active = 'runner'
  const first = add(g, 'bravado')
  exercise(g.play(first), pass)
  assert.ok(!g.flags.runs)
  assert.equal(agenda.zone, 'installed')
  assert.equal(g.runner.credits, 30 - first.card.cost!)
  exercise(g.makeRun('hq'), pass)
  exercise(g.play(add(g, 'bravado')), pass)
  assert.equal(g.flags.runs, 2)
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.runner.credits, 30 - 2 * first.card.cost! + 7)
})

test('Chain Reaction can trash ice and a root card while sparing a third Corp card', () => {
  const g = runner()
  for (const site of ['rd', 'hq', 'archives']) exercise(g.makeRun(site), pass)
  const wall = install(g, 'ice_wall', 'rd')
  const asset = install(g, 'pad_campaign', 'new')
  const spare = install(g, 'crisium_grid', 'hq')
  const breaker = install(g, 'corroder')
  const resource = install(g, 'daily_casts')
  exercise(g.play(add(g, 'chain_reaction')), d => pick(d, wall, asset, breaker))
  assert.equal(wall.zone, 'discard')
  assert.equal(asset.zone, 'discard')
  assert.equal(spare.zone, 'installed')
  assert.equal(breaker.zone, 'discard')
  assert.equal(resource.zone, 'installed')
})

test('Credit Kiting discounts the selected resource while leaving an affordable program in grip', () => {
  const g = runner()
  exercise(g.makeRun('archives'), pass)
  const event = add(g, 'credit_kiting')
  const casts = add(g, 'daily_casts')
  const breaker = add(g, 'corroder')
  exercise(g.play(event), d => pick(d, casts))
  assert.equal(casts.zone, 'installed')
  assert.equal(breaker.zone, 'hand')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 30 - event.card.cost!)
})

test('Moshing can save a fourth grip card and replace the chosen three', () => {
  const g = runner()
  const costs = ['corroder', 'mimic', 'daily_casts'].map(id => add(g, id))
  const saved = add(g, 'sure_gamble')
  const draw = g.runner.deck.slice(0, 3)
  const event = add(g, 'moshing')
  exercise(g.play(event), d => pick(d, ...costs))
  assert.deepEqual(g.runner.hand, [saved, ...draw])
  assert.ok(costs.every(p => p.zone === 'discard'))
  assert.equal(g.runner.credits, 33 - event.card.cost!)
})

test('Glut Cipher lets the Corp keep one of six cards faceup in Archives', () => {
  const g = runner()
  const choices = ['ice_wall', 'hedge_fund', 'pad_campaign', 'crisium_grid', 'hostile_takeover']
    .map(id => add(g, id, 'discard'))
  const spared = add(g, 'project_atlas', 'discard')
  for (const p of [...choices, spared]) p.faceup = true
  // An empty HQ means all five selected cards are trashed back from HQ.
  exercise(g.play(add(g, 'glut_cipher')), d => d.side === 'corp' ? pick(d, ...choices) : pass(d))
  assert.equal(g.runner.points, 0)
  assert.equal(g.corp.hand.length, 0)
  assert.equal(spared.zone, 'discard')
  assert.ok(spared.faceup)
  assert.ok(choices.every(p => p.zone === 'discard' && !p.faceup))
})

test('Labor Rights can recover an old heap card instead of one of the freshly trashed cards', () => {
  const g = runner()
  const old = add(g, 'corroder', 'discard')
  const a = add(g, 'daily_casts', 'deck')
  const b = add(g, 'sure_gamble', 'deck')
  const c = add(g, 'mimic', 'deck')
  const event = add(g, 'labor_rights')
  exercise(g.play(event), d => pick(d, old, a, c))
  assert.ok(event.marks.removed)
  assert.deepEqual(g.runner.discard, [b])
  assert.equal(g.runner.hand.length, 1)
  assert.ok([old, a, c].every(t => g.runner.deck.includes(t) || g.runner.hand.includes(t)))
})

test('Reshape swaps just the chosen two ice across three protected centrals', () => {
  const g = runner()
  const a = install(g, 'ice_wall', 'hq')
  const b = install(g, 'pop_up_window', 'rd')
  const c = install(g, 'wall_of_static', 'archives')
  exercise(g.play(add(g, 'reshape')), d => pick(d, a, c))
  assert.deepEqual([a.server, b.server, c.server], ['archives', 'rd', 'hq'])
  assert.ok([a, b, c].every(t => !t.rezzed))
})

test('Syn Attack lets the Corp discard its own choice of two cards from a larger HQ', () => {
  const g = runner()
  const a = add(g, 'ice_wall')
  const b = add(g, 'project_atlas')
  const c = add(g, 'hedge_fund')
  exercise(g.play(add(g, 'syn_attack')), d => pick(d, /Discard 2/, a, c))
  assert.deepEqual(g.corp.hand, [b])
  assert.ok([a, c].every(t => t.zone === 'discard' && !t.faceup))
})

test('Eye for an Eye trashes the selected grip card as the price of trashing an HQ operation', () => {
  const g = runner()
  const cost = add(g, 'daily_casts')
  const saved = add(g, 'corroder')
  const operation = add(g, 'hedge_fund')
  exercise(g.play(add(g, 'eye_for_an_eye')), d => {
    const trash = d.options.findIndex(o => o.accessSource === 'eye_for_an_eye')
    if (trash >= 0) return trash
    return d.phase === 'choice' ? pick(d, cost) : pass(d)
  })
  assert.equal(g.runner.tags, 1)
  assert.equal(operation.zone, 'discard')
  assert.equal(cost.zone, 'discard')
  assert.equal(saved.zone, 'hand')
})
