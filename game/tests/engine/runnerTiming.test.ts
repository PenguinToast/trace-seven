import { advance, assert, chooseAbility, create, fixture, installed, pile, test } from '../rulings/actionCases.ts'
import type { Stop } from '../../engine/timing.ts'

test('Emergency credits wait until before access and use the same estimate for unknown agendas and operations', () => {
  for (const id of ['bellona', 'hedge_fund']) {
    const g = fixture()
    const lunch = installed(g, 'no_free_lunch')
    const coalescence = installed(g, 'coalescence')
    pile(g, id)
    g.runner.credits = 1
    const windows: Stop[] = []
    advance(g.makeRun('rd'), (d) => {
      if (!d.window || d.side !== 'runner') return
      windows.push(d.window)
      return chooseAbility(lunch, 'gain')(d) ?? chooseAbility(coalescence)(d)
    })
    assert.deepEqual(windows, ['approach-server', 'approach-server'])
    assert.ok(g.flags['breach:rd'])
  }
})

test('An open, empty Archives gives only the free jack out with credit, jack out and hosted breaker abilities', () => {
  const g = fixture()
  installed(g, 'flip_switch')
  installed(g, 'no_free_lunch')
  const madani = installed(g, 'madani')
  g.host(madani, create(g, 'cleaver'))
  g.runner.credits = 3
  const decisions: string[] = []
  advance(g.makeRun('archives'), (d) => {
    if (d.side === 'runner') decisions.push(d.window ?? d.phase)
    return undefined
  })
  assert.deepEqual(decisions, ['movement'])
})

test('Rezzing Seraph opens Runner priority to jack out or draw before its encounter effect', () => {
  for (const id of ['flip_switch', 'stoneship_chart_room']) {
    const g = fixture()
    const tool = installed(g, id)
    const ice = create(g, 'seraph')
    advance(g.install(ice, 'rd', Infinity))
    pile(g, 'sure_gamble', 2)
    const run = g.makeRun('rd')
    const before = run.next().value!
    assert.equal(before.side, 'corp')
    const after = run.next(before.options.findIndex((o) => o.kind === 'rez')).value!
    assert.equal(after.window, 'approach-ice')
    assert.equal(after.side, 'runner')
    const use = after.options.findIndex((o) => o.card === tool.uid)
    assert.ok(use >= 0)
    run.next(use)
    assert.equal(tool.zone, 'discard')
    if (id === 'flip_switch') assert.ok(!g.flags.encounters)
    else assert.equal(g.runner.hand.length, 2)
  }
})

test('A declined tag removal returns after a fresh tag, ahead of a B-1001 response', () => {
  const g = fixture()
  const lunch = installed(g, 'no_free_lunch')
  installed(g, 'b_1001', 'new')
  installed(g, 'doomscroll', 'rd')
  pile(g, 'sure_gamble', 5, 'hand')
  g.runner.tags = 1
  const windows: Stop[] = []
  advance(g.makeRun('rd'), (d) => {
    if (!d.window || d.side !== 'runner') return
    windows.push(d.window)
    if (d.window === 'movement') return chooseAbility(lunch, 'remove-tag')(d)
  })
  assert.deepEqual(windows, ['initiation', 'encounter-ice', 'movement'])
  assert.equal(g.runner.tags, 1)
})

test('After a full break, Leech invites another play only when it can reach a derez threshold', () => {
  for (const counters of [0, 1]) {
    const g = fixture()
    const ice = installed(g, 'palisade', 'rd')
    installed(g, 'cleaver')
    installed(g, 'baklan_bochkin')
    installed(g, 'leech').counters.virus = counters
    let afterBreak = 0
    advance(g.makeRun('rd'), (d) => {
      if (d.window !== 'encounter-ice') return
      if (!g.run!.subs[0].broken) return d.options.findIndex((o) => o.dynamic === 'auto-pump-and-break')
      afterBreak++
      const use = d.options.findIndex(o => o.id === 'leech')
      return use >= 0 ? use : d.options.findIndex(o => o.id === 'baklan_bochkin')
    })
    assert.equal(afterBreak, counters ? 2 : 0)
    assert.equal(ice.rezzed, !counters)
  }
})
