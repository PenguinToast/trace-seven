import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d)
import { purge } from '../../engine/purge.ts'
import { unusedMemory } from '../../engine/memory.ts'
import { playQuote } from '../../engine/playPlan.ts'

test('MaxX mills before drawing. I’ve Had Worse responds only to net and meat damage', () => {
  for (const type of ['meat', 'net', 'core'] as const) {
    const g = runner(), id = identity(g, 'maxx_maximum_punk_rock')
    const p = add(g, 'ive_had_worse', 'deck')
    const missed = add(g, 'ive_had_worse', 'deck')
    add(g, 'sure_gamble', 'deck')
    exercise(g.emit('turnStart'))
    assert.equal(p.zone, 'hand')
    assert.equal(missed.zone, 'discard')
    exercise(g.damage(1, type, id))
    assert.equal(g.runner.hand.length, type === 'core' ? 0 : 3)
  }
})

test('Valencia enables Journalism from setup. Protesters lowers the opposing hand size and Vigil uses the modified size', () => {
  const g = runner()
  identity(g, 'valencia_estevez_the_angel_of_cayambe')
  const news = add(g, 'investigative_journalism')
  assert.equal(g.canInstall(news), false)
  exercise(g.emit('setup'))
  exercise(g.install(news))
  use(g, news)
  assert.equal(news.zone, 'discard')
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.corp.badPub, 2)
  exercise(g.play(add(g, 'itinerant_protesters')))
  assert.equal(g.handSize('corp'), 3)
  install(g, 'vigil')
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.hand.length, 1)
})

test('Showing Off reverses R&D multiaccess. Kim trashes only the first operation and Human First pays on theft', () => {
  const g = runner()
  identity(g, 'edward_kim_humanitys_hammer')
  install(g, 'r_d_interface')
  install(g, 'human_first')
  const [second, last] = g.corp.deck.slice(-2)
  exercise(g.play(add(g, 'showing_off')), pass)
  assert.equal(last.zone, 'discard')
  assert.equal(second.zone, 'deck')
  const before = g.runner.credits
  add(g, 'hostile_takeover')
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.credits, before + 1)
})

test('Wanton Destruction spends clicks to force random Corp trash. Day Job requires a full turn to play', () => {
  const g = runner()
  for (let i = 0; i < 4; i++) add(g, 'hedge_fund')
  const day = add(g, 'day_job')
  assert.equal(playQuote(g, day).clicks, 4)
  exercise(g.play(add(g, 'wanton_destruction')), d => d.options.some(o => o.label === '3 clicks') ? pick(d, '3 clicks') : pass(d))
  assert.equal(g.corp.hand.length, 1)
  assert.equal(g.runner.clicks, 1)
  assert.ok(!g.flags['breach:hq'])
})

test('Each cutlery event trashes the first matching fully broken ice. Gravedigger can mill for the resulting counter', () => {
  for (const [event, id] of [['knifed', 'ice_wall'], ['forked', 'rototurret'], ['spooned', 'enigma']]) {
    const g = runner()
    const ai = install(g, 'eater')
    const dig = install(g, 'gravedigger')
    const t = install(g, id, 'hq')
    activate(g, t)
    exercise(g.play(add(g, event)), d => {
      if (!g.run) return pick(d, 'HQ')
      if (d.phase === 'encounter-ice') {
        const option = d.options.findIndex(o => o.card === ai.uid && !!o.breakCount)
        if (option >= 0) return option
      }
      return pass(d)
    })
    assert.equal(t.zone, 'discard')
    assert.equal(dig.counters.virus, 1)
    const top = g.corp.deck[0]
    use(g, dig)
    assert.equal(top.zone, 'discard')
    assert.equal(dig.counters.virus, 0)
  }
})

test('Hivemind can fund a different virus without duplicating counters. Progenitor preserves one through a purge', () => {
  const g = runner()
  const parent = install(g, 'progenitor')
  const hive = add(g, 'hivemind')
  exercise(g.install(hive), d => pick(d, parent))
  assert.equal(hive.host, parent)
  install(g, 'memstrips')
  const cache = install(g, 'cache')
  const darwin = install(g, 'darwin')
  const nursery = install(g, 'virus_breeding_ground')
  install(g, 'data_folding')
  const before = g.runner.credits
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.credits, before + 1)
  assert.equal(unusedMemory(g), 7 - cache.card.memory! - darwin.card.memory! - parent.card.memory!)
  use(g, nursery, d => pick(d, hive))
  assert.equal(g.strength(darwin), 2)
  use(g, cache, d => pick(d, hive))
  assert.equal(hive.counters.virus, 1)
  assert.equal(cache.counters.virus, 3)
  exercise(purge(g))
  assert.equal(hive.counters.virus, 1)
  assert.equal(cache.counters.virus, 0)
  use(g, cache)
  assert.equal(g.strength(darwin), 0)
  assert.equal(g.runner.credits, before + 3)
})

test('Archives Interface removes one discard without accessing it. Uninstall returns active hardware to the grip', () => {
  const g = runner()
  const hw = install(g, 'archives_interface')
  const targets = [add(g, 'hedge_fund', 'discard'), add(g, 'hedge_fund', 'discard')]
  exercise(g.makeRun('archives'), yes)
  assert.equal(targets.filter(t => t.marks.removed).length, 1)
  exercise(g.play(add(g, 'uninstall')), d => pick(d, hw))
  assert.equal(hw.zone, 'hand')
})

test('Qianju protects through the Corp turn after being chopped. Stim Dealer and Amped Up cannot be prevented', () => {
  const g = runner()
  const hw = install(g, 'qianju_pt')
  const bot = install(g, 'chop_bot_3000')
  exercise(g.emit('turnStart'), d => d.options.some(o => o.card === hw.uid) ? pick(d, hw) : yes(d))
  assert.equal(hw.zone, 'discard')
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.hand.length, 1)
  g.serial++
  exercise(g.tag(1))
  assert.equal(g.runner.tags, 0)
  exercise(g.tag(1))
  assert.equal(g.runner.tags, 1)
  exercise(g.trash(bot))
  const stim = install(g, 'stim_dealer')
  install(g, 'sacrificial_clone')
  for (let i = 0; i < 3; i++) exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.clicks, 5)
  assert.equal(stim.counters.power, 0)
  add(g, 'sure_gamble')
  exercise(g.play(add(g, 'amped_up')))
  assert.equal(g.runner.core, 2)
  assert.equal(g.runner.clicks, 8)
})
