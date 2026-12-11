import assert from 'node:assert/strict'
import test from 'node:test'
import { duringRun, type Decision, type Piece } from '../../engine/api.ts'
import { add, exercise, fixture, identity, idx, install, live, pass, scored, use } from '../rulings/corpRulingsHelpers.ts'

function position() {
  const g = fixture()
  g.active = 'runner'
  g.runner.clicks = 2
  return g
}

const choose = (d: Decision, p: Piece) => idx(d, p) >= 0 ? idx(d, p) : pass(d)

test('Cataloguer into Ganked! retains encounter plays but excludes run-only costs in every timing mode', () => {
  for (const mode of ['smart', 'able', 'always', 'run']) {
    const g = position()
    g.flags['success:rd'] = g.runner.tags = g.flags.nextMainAccess = 1
    const cat = install(g, 'cataloguer')
    const room = live(g, 'the_red_room', 'hq')
    room.counters.power = 1
    const sources = [
      room, live(g, 'b_1001'), identity(g, 'leo_construction_labor_solutions'),
      live(g, 'perfect_recall'), scored(g, 'project_yagi_uda', 1), scored(g, 'transport_monopoly', 1),
    ]
    const ice = live(g, 'bumi_1_0', 'rd')
    add(g, 'palisade')
    const second = add(g, 'offworld_office', 'deck')
    const ganked = add(g, 'ganked', 'deck')
    if (mode === 'always') g.apply('corp', 'windows')
    if (mode === 'able') g.apply('corp', 'stop/encounter-ice/able')
    let runner = false, corp = false
    const answer = (d: Decision) => {
      if (d.focus === cat && d.options.some(o => o.answer === false))
        return d.options.findIndex(o => o.answer === false)
      if (g.run?.flags.forcedDepth && d.window === 'encounter-ice') {
        assert.equal(duringRun(g), mode === 'run')
        if (d.side === 'runner') {
          runner = true
          assert.ok(d.options.some(o => o.kind === 'continue'))
        } else {
          corp = true
          for (const p of sources) assert.equal(idx(d, p) >= 0, mode === 'run', mode + ' ' + p.id)
        }
      }
      return d.focus === ganked ? choose(d, ice) : pass(d)
    }
    if (mode === 'run') exercise(g.makeRun('rd'), answer)
    else use(g, cat, answer)
    assert.ok(runner, mode)
    assert.equal(corp, mode === 'always' || mode === 'run')
    assert.ok(g.runner.scored.includes(second))
  }
})

test('False Lead can take the last two clicks before a Manegarm toll or the pass of Vertigo', () => {
  for (const id of ['manegarm_skunkworks', 'vertigo', 'tithe']) {
    const g = position()
    g.runner.credits = 1
    const lead = scored(g, 'false_lead')
    live(g, id, 'rd')
    const agenda = add(g, 'offworld_office', 'deck')
    exercise(g.makeRun('rd'), d => choose(d, lead))
    assert.equal(g.runner.scored.includes(agenda), id === 'tithe')
    assert.equal(lead.zone, id === 'tithe' ? 'scored' : 'other')
  }
})

test('Mavirus can purge before Tranquilizer derezzes its host or Fermenter pays out', () => {
  for (const id of ['tranquilizer', 'fermenter']) {
    const g = position()
    const ice = live(g, 'palisade', 'rd')
    const virus = install(g, id)
    const grid = install(g, 'mavirus', 'hq')
    const window = id === 'fermenter' ? 'response' : 'start-window'
    virus.counters.virus = 1
    assert.equal(g.window(window).next().done, true)
    virus.counters.virus = id === 'fermenter' ? 4 : 2
    exercise(g.window(window), d => choose(d, grid))
    assert.equal(grid.zone, 'discard')
    assert.equal(virus.counters.virus, 0)
    if (id === 'tranquilizer') {
      exercise(g.emit('turnStart'))
      assert.equal(virus.counters.virus, 1)
      assert.ok(ice.rezzed)
    }
  }
})

test('Vladisibirsk can rez and move advancements before the Runner turn expires', () => {
  const g = position()
  const agenda = install(g, 'offworld_office', 'new')
  const grid = install(g, 'vladisibirsk_city_grid', agenda.server)
  grid.counters.advancement = 2
  exercise(g.window('end-window'), d => choose(d, d.window ? grid : agenda))
  assert.ok(grid.rezzed)
  assert.equal(agenda.counters.advancement, 2)
})

test('Prāna can intercept tagged Vicsek damage and Remastered Edition can turn on Isaac’s boost', () => {
  for (const tags of [0, 1]) {
    const g = position()
    g.runner.tags = tags
    live(g, 'vicsek', 'rd')
    const prana = install(g, 'prana_condenser', 'new')
    exercise(g.makeRun('rd'), d => d.focus === prana ? 0 : choose(d, prana))
    assert.equal(prana.counters.power ?? 0, tags)
    assert.equal(prana.rezzed, !!tags)
  }
  for (const boost of [false, true]) {
    const g = position()
    const edition = scored(g, 'remastered_edition', 1)
    const ice = live(g, 'palisade', 'rd')
    if (boost) live(g, 'isaac_liberdade', 'rd')
    install(g, 'cleaver')
    g.runner.credits = 1
    exercise(g.makeRun('rd'), d => {
      if (d.window === 'approach-ice') return choose(d, edition)
      if (d.focus === edition) return choose(d, ice)
      const i = d.options.findIndex(o => o.dynamic === 'auto-pump-and-break')
      return i >= 0 ? i : pass(d)
    })
    assert.equal(g.strength(ice), boost ? 4 : 2)
    assert.equal(!!g.flags.success, !boost)
  }
})

test('A facedown Spin Doctor or Moon Pool can move a threatened agenda without checking its identity', () => {
  for (const id of ['spin_doctor', 'moon_pool']) {
    for (const card of ['offworld_office', 'hedge_fund']) {
      const g = position()
      const spin = id === 'spin_doctor'
      const asset = install(g, id, 'new')
      g.corp.hand.length = 0
      const target = add(g, card, spin ? 'deck' : 'hand')
      exercise(g.makeRun(spin ? 'rd' : 'hq'), d => {
        if (d.side !== 'corp') return pass(d)
        if (!d.window) return choose(d, target)
        return spin && asset.rezzed ? pass(d) : choose(d, asset)
      })
      assert.equal(target.zone, spin ? 'hand' : 'deck')
    }
  }
})

test('Off-site steal defenses apply to a faceup agenda, but skip empty or replaced accesses', () => {
  for (const id of ['magistrate_revontulet', 'vera_ivanovna_shuyskaya', 'phat_gioan_baotixita', 'the_red_room', 'perfect_recall']) {
    const g = position()
    const defense = install(g, id, id === 'the_red_room' ? 'hq' : 'new')
    const decline = (d: Decision) => {
      if (d.side === 'corp' && d.window) assert.fail(id + ' at ' + d.window)
      return pass(d)
    }
    exercise(g.makeRun('archives'), decline)
    if (id !== 'the_red_room') exercise(g.play(add(g, 'chastushka')), decline)
    const agenda = install(g, 'sacrifice_zone_expansion', 'new')
    g.runner.credits = 2
    exercise(g.makeRun(agenda.server!), d => d.options.some(o => o.kind === 'rez') ? choose(d, defense) : pass(d))
    assert.ok(defense.rezzed, id)
    assert.equal(g.runner.scored.includes(agenda), id !== 'magistrate_revontulet')
  }
})

test('Anoetic Void can be supplied from another server before its approach trigger', () => {
  for (const id of ['charlotte_cacador', 'cybersand_harvester', 'spin_doctor']) {
    const g = position()
    const grid = live(g, 'anoetic_void', 'hq')
    const cash = id !== 'spin_doctor'
    const supplier = cash ? live(g, id) : install(g, id, 'new')
    if (cash) {
      g.corp.credits = 0
      if (id === 'charlotte_cacador') supplier.counters.advancement = 1
      else g.store(supplier, 2)
    } else g.corp.hand.length = 0
    exercise(g.makeRun('hq'), d => {
      if (d.focus === grid && (!d.earlyChoice || d.options.some(o => o.answer))) return 0
      return choose(d, supplier)
    })
    assert.ok(!g.flags.success, id)
    assert.equal(g.corp.hand.length, cash ? 3 : 0)
  }
})

test('Shackleton Grid distinguishes spendable credits from credits waiting to pay out', () => {
  for (const id of ['daily_casts', 'red_team', 'side_hustle', 'telework_contract', 'cezve', 'mantle']) {
    const g = position()
    install(g, 'shackleton_grid', 'rd')
    live(g, 'palisade', 'rd')
    install(g, 'cleaver')
    const money = install(g, id)
    assert.ok(money.counters.credit > 0)
    const stop = g.makeRun('rd').next().value!
    assert.equal(stop.window, ['cezve', 'mantle'].includes(id) ? 'approach-ice' : 'encounter-ice', id)
  }
})
