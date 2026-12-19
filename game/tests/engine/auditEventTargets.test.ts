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
