import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, next, options, play, put, rez } from '../rulings/rigCases.ts'
import { scored } from '../rulings/corpRulingsHelpers.ts'
import type { Decision, Flow } from '../../engine/api.ts'

function windows(flow: Flow, side: 'corp' | 'runner') {
  const seen: string[] = []
  play(flow, d => {
    if (d.window && d.side === side) seen.push(d.window)
    return next(d)
  })
  return seen
}

test('The final rez window covers possible redirects, without predicting a private Baker choice', () => {
  for (const source of ['maintenance_access', 'baker', 'no stealth', 'plain']) {
    for (const target of ['hq', 'rd']) {
      const g = fixture()
      put(g, 'manegarm_skunkworks', target)
      g.corp.credits = 0
      if (source === 'baker') put(g, 'mantle')
      const flow = source === 'plain' ? g.makeRun('archives') :
        source === 'maintenance_access' ? g.play(add(g, source)) : options(g, put(g, 'baker'))[0].exec!()
      const covered = source === 'baker' || (source === 'maintenance_access' && target === 'hq')
      assert.deepEqual(windows(flow, 'corp'), covered ? ['approach-server'] : [], source + ' ' + target)
    }
  }
})

test('Replacement and follow-up accesses get the same single rez opportunity for a defense or a bluff', () => {
  for (const id of ['eru_ayase_pessoa', 'beatriz_friere_gonzalez', 'pinhole_threading', 'virtuoso']) {
    for (const card of ['angelique_garza_correa', 'manegarm_skunkworks']) {
      const g = fixture()
      put(g, card, id === 'virtuoso' ? 'hq' : 'rd')
      if (id === 'virtuoso') {
        put(g, id)
        g.flags['mark:archives'] = 1
      }
      const flow = id === 'virtuoso' ? g.makeRun('archives') :
        id === 'pinhole_threading' ? g.play(add(g, id)) : options(g, put(g, id))[0].exec!()
      assert.deepEqual(windows(flow, 'corp'), ['approach-server'], id + ' ' + card)
    }
  }
})

test('A later Virtuoso breach can be defended, but Perfect Recall expires before it', () => {
  const g = fixture()
  put(g, 'virtuoso')
  add(g, 'hedge_fund')
  rez(g, 'perfect_recall', 'rd')
  g.flags['mark:archives'] = 1
  assert.deepEqual(windows(g.makeRun('archives'), 'corp'), [])
  assert.equal(g.flags['breach:hq'], 1)
})

test('A charged public source gives away neither its private target nor its absence', () => {
  function check(d: Decision | undefined, side: string, legal: boolean) {
    assert.equal(d?.side, side)
    if (d?.window !== 'end-window') assert.equal(d?.pause?.reason, 'board')
    assert.equal(d?.options.some(o => o.kind === 'ability'), legal)
    assert.ok(d?.options.some(o => o.kind === 'continue'))
  }
  for (const legal of [true, false]) {
    const g = fixture()
    rez(g, 'tithe')
    const yagi = scored(g, 'project_yagi_uda', 1)
    add(g, legal ? 'palisade' : 'hedge_fund')
    check(g.makeRun('hq').next().value!, 'corp', legal)
    yagi.counters.agenda = 0
    assert.equal(g.window('approach-ice').next().done, true)

    const h = fixture(undefined, 'arissana_rocha_nahu_street_artist')
    add(h, legal ? 'cleaver' : 'sure_gamble')
    put(h, 'palisade', 'hq')
    check(h.makeRun('hq').next().value!, 'runner', legal)
    h.runner.identity.marks.used = h.serial
    assert.equal(h.window('approach-ice').next().value!.side, 'corp')

    const k = fixture(), grid = rez(k, 'vladisibirsk_city_grid', 'new')
    grid.counters.advancement = 2
    put(k, legal ? 'offworld_office' : 'calvin_b4l3y', grid.server)
    check(k.window('end-window').next().value!, 'corp', legal)
    grid.counters.advancement = 1
    assert.equal(k.window('end-window').next().done, true)
  }
})

test('A protected remote offers early rezzes together and does not ask for the same rez twice', () => {
  for (const id of ['mitra_aman', 'manegarm_skunkworks', 'zato_city_grid', 'offworld_office']) {
    const g = fixture('jinteki_restoring_humanity')
    const root = put(g, id, 'new')
    rez(g, 'palisade', root.server)
    assert.deepEqual(windows(g.makeRun(root.server!), 'corp'), ['initiation'], id)
  }
})

test('Early Rime can price out a break. Any facedown ice gives cover at the same strength threshold', () => {
  for (const id of ['rime', 'palisade']) {
    const g = fixture('jinteki_restoring_humanity')
    const inner = put(g, id, 'new')
    const outer = rez(g, 'palisade', inner.server)
    put(g, 'cleaver')
    g.runner.credits = 3
    const d = g.makeRun(inner.server!).next().value!
    assert.equal(d.side, 'corp')
    assert.equal(d.window, 'approach-ice')
    assert.equal(g.run!.ice, outer)
    assert.equal(d.options.some(o => o.card === inner.uid), id === 'rime')
  }
})

test('Emergency money covers the toll plus the access, and skips empty or completely replaced accesses', () => {
  for (const toll of ['manegarm_skunkworks', 'cayambe_grid']) {
    const g = fixture(), root = rez(g, toll, 'new')
    put(g, 'coalescence')
    if (toll === 'cayambe_grid')
      for (let i = 0; i < 2; i++) put(g, 'palisade', root.server).counters.advancement = 1
    g.runner.credits = 3
    g.runner.clicks = 1
    play(g.makeRun(root.server!), d => {
      const i = d.options.findIndex(o => o.id === 'coalescence' || o.label.startsWith('Pay '))
      return i < 0 ? next(d) : i
    })
    assert.ok(g.flags.success, toll)
  }
  for (const target of ['hq', 'rd', 'archives', 'chastushka']) {
    const g = fixture()
    put(g, 'coalescence')
    put(g, 'no_free_lunch')
    g.corp.deck.length = 0
    g.runner.credits = 1
    if (target === 'chastushka') add(g, 'hedge_fund')
    const flow = target === 'chastushka' ? g.play(add(g, target)) : g.makeRun(target)
    assert.deepEqual(windows(flow, 'runner'), [], target)
  }
})

test('Before a breach count delayed bonuses only up to the public pile size, regardless of its contents', () => {
  for (const count of [1, 2]) for (const card of ['bellona', 'hedge_fund']) {
    const g = fixture()
    g.goal = 7
    g.corp.deck.length = 0
    for (let i = 0; i < count; i++) add(g, card, 'deck')
    put(g, 'coalescence')
    put(g, 'devadatta_drone')
    g.runner.credits = 6
    let reminders = 0
    play(g.makeRun('rd'), d => {
      if (d.window === 'approach-server' && d.side === 'runner') reminders++
      if (d.phase === 'movement' && !d.window) return next(d)
      const i = d.options.findIndex(o => o.id === 'coalescence' || o.kind === 'steal' || /^Spend 1/.test(o.label))
      return i < 0 ? next(d) : i
    })
    assert.equal(reminders, count === 1 ? 0 : 2)
    assert.equal(g.runner.points, card === 'bellona' ? 3 * count : 0)
  }
})
