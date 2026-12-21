import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { hasPurgeEffect, purge } from '../../engine/purge.ts'
import { InvalidPick } from '../../engine/groupPick.ts'
import { programTrashChoices } from '../../engine/installPlan.ts'
import { decks } from '../../catalog.ts'
import { add, exercise, fixture, install, pass, pick, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { packBoard } from '../../engine/playback.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { reopen } from './restore.ts'

function board() {
  const g = fixture()
  g.active = 'runner'
  start(g)
  g.runner.credits = 40
  for (const p of g.corp.hand.slice()) g.move(p, 'deck')
  return g
}

test('created copies go out of play instead of entering the stack or heap, even after being played', () => {
  const g = board()
  for (const [event, target] of [
    ['reboot_stolen_contacts', 'easy_mark'], ['reboot_fuzzing', 'tinkering'],
    ['reboot_smashing_spree', 'reboot_demolition_run'],
  ]) {
    exercise(g.play(add(g, event)))
    const copies = g.runner.hand.filter(t => t.id === target)
    assert.equal(copies.length, 3)
    const [play, deck, discard] = copies
    if (target === 'easy_mark') {
      const credits = g.runner.credits
      exercise(g.play(play))
      assert.equal(g.runner.credits, credits + 3)
      assert.equal(play.marks.removed, 1)
    }
    g.move(deck, 'deck')
    exercise(g.trash(discard))
    assert.equal(deck.marks.removed, 1)
    assert.equal(discard.marks.removed, 1)
  }
})

test('Mako creates five distinct secret events before the opening draw, then optionally spends all counters', () => {
  const format = 'history:reboot-new_normal:'
  let g = new Match('mako', decks['starter-corp'], {
    ...decks['starter-runner'], format, identity: 'reboot_mako_shuusei_black_sheep',
  })
  for (const id of ['reboot_market_disruption', 'reboot_bad_seed', 'reboot_fuzzing', 'reboot_for_the_laughs', 'reboot_downsizing']) {
    const options = g.project('runner').actions
    const action = options.find(t => t.id === id)
    assert.ok(action, id)
    assert.ok(g.hosted(g.runner.identity).every(t => !options.some(o => o.id === t.id)))
    assert.equal(g.runner.hand.length, 0)
    g.apply('runner', action.key)
    g = reopen(g)
  }
  const p = g.runner.identity
  const first = g.hosted(p)[0]
  assert.ok(g.hosted(p).every(t => !t.faceup))
  assert.ok(!JSON.stringify(g.project('corp')).includes(first.id))
  start(g)
  g.active = 'runner'
  exercise(g.makeRun('archives'), pass)
  assert.ok(hasPurgeEffect(g))
  const ground = install(g, 'virus_breeding_ground')
  ground.counters.virus = 1
  g.runner.clicks = 1
  use(g, ground)
  assert.equal(p.counters.virus, 2)
  exercise(purge(g))
  assert.equal(g.flags.purgedCounters, 2)
  assert.equal(p.counters.virus, 0)
  assert.equal(g.hosted(p).length, 5)
  p.counters.virus = 3
  exercise(g.makeRun('archives'), pass)
  assert.equal(p.counters.virus, 4)
  const corp = g.corp.credits
  exercise(g.makeRun('archives'), d => d.prompt === 'Play an event' ? pick(d, first) : pass(d))
  assert.equal(p.counters.virus, 0)
  assert.equal(g.corp.credits, corp - 2)
  assert.equal(first.marks.removed, 1)
})

test('Mako can finish a partial setup after reopening without duplicating or revealing hosted events', () => {
  const format = 'history:reboot-new_normal:'
  let g = new Match('mako-group', { ...decks['starter-corp'], format }, {
    ...decks['starter-runner'], format, identity: 'reboot_mako_shuusei_black_sheep',
  }, undefined, undefined, true)
  const first = g.project('runner').actions[0]
  g.apply('runner', first.key)
  g = reopen(g)
  const view = g.project('runner')
  const hosted = view.runner.identity.hosted![0]
  assert.equal(hosted.id, first.id)
  assert.deepEqual(view.pickProgress?.picked, [hosted.uid])
  assert.ok(view.actions.every(o => o.id !== first.id))
  const remaining = view.actions.slice(0, 4)
  const keys = remaining.map(o => o.key)
  assert.throws(() => g.apply('runner', keys[0], { pickKeys: [keys[0], ...keys.slice(0, 3)] }), InvalidPick)
  g.apply('runner', keys[0], { pickKeys: keys })
  assert.deepEqual(g.project('runner').runner.identity.hosted!.map(t => t.id), [first.id, ...remaining.map(o => o.id)])
  for (const side of ['corp', 'spectator'] as const)
    assert.ok(g.project(side).runner.identity.hosted!.every(t => !t.id))
})

function checkRecordedFlip(g: Match, front: string, back: string) {
  for (const seat of ['corp', 'runner', 'omni'] as const) {
    const view = g.project(seat)
    const line = view.logMessages!.find(row => row.cause?.kind === 'card' && row.cause.id === back)
    assert.ok(line?.cause?.kind === 'card')
    assert.equal(line.action?.id, front)
    assert.equal(line.cause.playAt, undefined)
    checkStoredBoard({ ...packBoard(view), actions: [] })
  }
}

test('the current flips on the third qualifying turn and pays once when an agenda is stolen', () => {
  const g = board(), p = add(g, 'reboot_on_the_trail')
  exercise(g.play(p))
  const credits = g.runner.credits
  for (let turn = 0; turn < 3; turn++) {
    delete g.flags['success:archives']
    exercise(g.makeRun('archives'), pass)
    exercise(g.makeRun('archives'), pass)
  }
  assert.equal(g.runner.credits, credits + 3)
  assert.equal(p.id, 'reboot_moment_of_truth')
  checkRecordedFlip(g, 'reboot_on_the_trail', 'reboot_moment_of_truth')
  const payout = g.project('runner').resources!.find(r => r.kind === 'credits' && r.amount === 3)
  assert.equal(payout?.sourceId, 'reboot_on_the_trail')
  assert.equal(payout?.sourceUid, p.uid)
  exercise(g.agenda(add(g, 'offworld_office'), 'runner'))
  assert.equal(g.runner.credits, credits + 10)
  assert.equal(p.id, 'reboot_on_the_trail')
  assert.equal(p.zone, 'discard')
})

test('Epiph4ny funds a breaker, cannot fund an install that trashes it, and reverts when trashed', () => {
  const g = board(), p = add(g, 'reboot_futureproofing')
  exercise(g.play(p), d => d.prompt === 'Choose a server' ? pick(d, 'HQ') : pass(d))
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(p.id, 'reboot_epiph4ny')
  checkRecordedFlip(g, 'reboot_futureproofing', 'reboot_epiph4ny')
  assert.equal(p.zone, 'installed')
  g.runner.credits = 0
  assert.equal(g.money('runner', 'play', add(g, 'sure_gamble')), 0)
  const b = add(g, 'corroder')
  assert.ok(!programTrashChoices(g, b, 0).includes(p))
  exercise(g.install(b), pass)
  assert.equal(p.counters.credit, 5)
  exercise(g.trash(p))
  assert.equal(p.id, 'reboot_futureproofing')
  assert.equal(p.zone, 'discard')
})

test('Cloudburst searches only cloud breakers, and its condition expires with the host', () => {
  const g = board(), t = add(g, 'reboot_gs_sherman_m3', 'deck'), p = add(g, 'reboot_cloudburst')
  exercise(g.play(add(g, 'reboot_cloudburst')), pass)
  assert.equal(t.zone, 'deck')
  exercise(g.play(p), d => pick(d, t))
  assert.equal(t.zone, 'installed')
  assert.equal(p.host, t)
  assert.equal(g.strength(t), t.card.strength! + 1)
  exercise(g.trash(t))
  assert.equal(p.zone, 'discard')
})

test('Company Mixer draws before bottoming and returns with both recurring run events on a score', () => {
  const g = board(), p = add(g, 'reboot_company_mixer'), q = g.runner.deck[0]
  const size = g.runner.hand.length
  const dots = add(g, 'reboot_connect_the_dots', 'discard')
  const laughs = add(g, 'reboot_for_the_laughs', 'discard')
  exercise(g.play(p), d => d.options.some(o => o.card === q.uid) ? pick(d, q) : pass(d))
  assert.equal(g.runner.deck.at(-1), q)
  assert.equal(g.runner.hand.length, size)
  exercise(g.emit('score', add(g, 'offworld_office')))
  assert.ok([p, dots, laughs].every(t => t.zone === 'hand'))
})

test('Repurpose checks and pays all three installed cards before drawing', () => {
  const g = board(), p = add(g, 'reboot_repurpose')
  install(g, 'corroder')
  install(g, 'gordian_blade')
  assert.ok(!g.canPlay(p))
  install(g, 'mimic')
  assert.ok(g.canPlay(p))
  const keep = install(g, 'daily_casts')
  const size = g.runner.hand.length
  exercise(g.play(p), d => d.options.findIndex(o => o.card !== keep.uid))
  assert.equal(g.runner.hand.length, size + 6)
  assert.deepEqual(g.rig, [keep])
})

test('By Popular Demand retains the remaining runs across recovery and ends the action phase', () => {
  let g = board()
  const event = add(g, 'reboot_by_popular_demand')
  step(g, 'credit')
  step(g, 'play', event)
  let choices = 0
  for (let i = 0; i < 40 && g.active === 'runner' && !g.flags.terminal; i++) {
    g = reopen(g)
    const actions = g.project(g.actingSeat).actions
    const archives = actions.find(a => a.mode === 'archives')
    if (archives) choices++
    const next = archives ?? actions.find(a => a.kind === 'continue') ?? actions[0]
    g.apply(g.actingSeat, next.key)
  }
  assert.equal(choices, 4)
  assert.equal(g.flags['lastSuccess:archives'], 4)
  assert.equal(g.runner.clicks, 0)
})

test('R&D run events count cards from the deck, excluding roots, for income and install discounts', () => {
  const g = board()
  install(g, 'r_d_interface')
  install(g, 'red_herrings', 'rd')
  add(g, 'hedge_fund', 'deck')
  add(g, 'hedge_fund', 'deck')
  const dots = add(g, 'reboot_connect_the_dots'), size = g.runner.hand.length
  const credits = g.runner.credits
  exercise(g.play(dots), pass)
  assert.equal(g.runner.credits, credits - dots.card.cost! + 2)
  assert.equal(g.runner.hand.length, size)
  const hw = add(g, 'hq_interface', 'deck')
  exercise(g.play(add(g, 'reboot_reverse_engineering')), pass)
  assert.equal(hw.zone, 'deck')
  const event = add(g, 'reboot_reverse_engineering')
  exercise(g.play(event), d => d.options.some(o => o.card === hw.uid) ? pick(d, hw) : pass(d))
  assert.equal(hw.zone, 'installed')
  assert.equal(hw.marks.installFee, hw.card.cost! - 2)
})

test('For the Laughs trashes only the first of multiple HQ accesses', () => {
  const g = board()
  install(g, 'hq_interface')
  const a = add(g, 'hedge_fund'), b = add(g, 'hedge_fund')
  const event = add(g, 'reboot_for_the_laughs')
  exercise(g.play(event), d => {
    const i = d.options.findIndex(o => o.accessSource === event.id)
    return i < 0 ? pass(d) : i
  })
  assert.equal([a, b].filter(t => t.zone === 'discard').length, 1)
})

test('Multitasking discounts both installs but excludes programs', () => {
  const g = board(), hw = add(g, 'hq_interface'), res = add(g, 'daily_casts')
  const prog = add(g, 'corroder')
  exercise(g.play(add(g, 'reboot_multitasking')), pass)
  assert.ok(g.runner.hand.includes(hw) && g.runner.hand.includes(res))
  exercise(g.play(add(g, 'reboot_multitasking')), d => {
    if (d.options.some(o => o.card === hw.uid || o.card === res.uid)) {
      assert.ok(!d.options.some(o => o.card === prog.uid))
      return pick(d, hw, res)
    }
    return pass(d)
  })
  for (const card of [hw, res]) assert.equal(card.marks.installFee, card.card.cost! - 2)
  assert.equal(g.flags['success:hq'], 2)
})

test('Stakeout takes run events for free and charges only for chosen non-run cards', () => {
  for (const credits of [1, 2]) {
    const g = board()
    const run = add(g, 'dirty_laundry', 'deck'), other = add(g, 'easy_mark', 'deck')
    const missed = add(g, 'corroder', 'deck')
    g.runner.credits = credits
    exercise(g.play(add(g, 'reboot_stakeout')), d => other.zone === 'deck' ? pick(d, other) : pass(d))
    assert.equal(run.zone, 'hand')
    assert.equal(other.zone, 'hand')
    assert.equal(missed.zone, 'deck')
    assert.equal(g.runner.credits, credits - 1)
  }
})

test('Downsizing taxes advancement and purge; Bad Seed can seed unrezzed ice; Blue Monday recurs from an empty pool', () => {
  const g = board(), ice = install(g, 'ice_wall', 'rd')
  exercise(g.play(add(g, 'reboot_bad_seed')), d => pick(d, ice))
  assert.equal(ice.counters.virus, 1)
  exercise(g.play(add(g, 'reboot_downsizing')))
  const n = g.corp.credits
  exercise(g.emit('advance', ice))
  exercise(g.emit('purge'))
  assert.equal(g.corp.credits, n - 2)
  const monday = add(g, 'reboot_blue_monday')
  exercise(g.play(monday))
  assert.equal(g.runner.credits, 3)
  exercise(g.emit('turnStart'))
  assert.equal(monday.zone, 'discard')
  g.runner.credits = 0
  exercise(g.emit('turnStart'))
  assert.equal(monday.zone, 'hand')
})
