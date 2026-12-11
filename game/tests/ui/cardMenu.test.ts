import assert from 'node:assert/strict'
import test from 'node:test'
import { labeled, msg } from '../../engine/messages.ts'
import { board, cardMenu } from '../../ui/table/board.ts'
import { commandLabels } from '../../ui/table/commandLabels.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

test('A hosted install totals a single quoted price but leaves a choice of prices open', () => {
  for (const several of [false, true]) {
    const g = fixture()
    g.active = 'runner'
    start(g)
    g.runner.credits = 12
    const cafe = install(g, 'paules_cafe')
    g.host(cafe, add(g, 'cleaver'))
    if (several) g.host(cafe, add(g, 'leech'))
    add(g, 'leech')
    step(g, 'credit')
    const v = g.project('runner')
    const chosen = v.rig.find(f => f.uid === cafe.uid)!
    const list = board(v, v.actions, chosen).primary
    const play = list.find(a => a.abilityMode === 'install')!
    const { option, spoken } = commandLabels(v, list, chosen)(play)
    assert.ok(option?.cost)
    assert.equal(option.cost, several ? '1₡ + install cost' : 'Pay 4₡ total')
    assert.ok(spoken.includes(option.cost))
    if (!several) assert.match(spoken, /Cleaver.*1₡.*3₡/)
    // A translated or rewritten command cannot change its quote. Conversely,
    // a caption alone must never cause the UI to calculate a price.
    const labels = commandLabels(v, list, chosen)
    assert.deepEqual(labels({ ...play, ...labeled(msg('Install')) }).option, option)
    assert.equal(labels({ ...play, terms: undefined }).option?.cost, undefined)
    assert.ok(!g.project('corp').actions.some(a => a.card === cafe.uid))
    play.terms!.cost = msg('Install')
    const fresh = g.project('runner').actions.find(a => a.key === play.key)!
    assert.equal(labels(fresh).option?.cost, option.cost)
  }
})

test('Only the one-effect version of a Smart timing question uses the single-choice menu', () => {
  for (const one of [false, true]) {
    const g = fixture(true)
    g.active = 'runner'
    start(g)
    g.runner.clicks = 1
    live(g, 'wall_to_wall')
    if (one) live(g, 'spin_doctor')
    g.apply('runner', 'stop/start-window/always')
    step(g, 'credit')
    step(g, 'end-turn')
    const v = g.project('corp')
    assert.equal(v.earlyChoice?.id, 'wall_to_wall')
    assert.equal(cardMenu(v, v.actions), one ? 'effects' : undefined)
    const answer = v.actions.find(a => a.earlyAnswer)!
    const pass = v.actions.find(a => a.kind === 'continue')!
    assert.equal(cardMenu(v, [answer, pass]), undefined)
  }
})
