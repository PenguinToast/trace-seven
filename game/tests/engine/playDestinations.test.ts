import test from 'node:test'
import assert from 'node:assert/strict'
import * as L from '../../engine/logMessages.ts'
import { semanticIds } from '../../engine/choices.ts'
import { eventNumber } from '../../engine/eventWindow.ts'
import { publicAction } from '../../engine/projection.ts'
import { boardEvents, eventCaption, newLogLines } from '../../logEvents.ts'
import { add, exercise, fixture, install, live, pass, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('Petty Cash goes to Archives from HQ and leaves the game when replayed from Archives', () => {
  for (const zone of ['hand', 'discard'] as const) {
    const g = fixture()
    const held = add(g, 'petty_cash')
    const played = add(g, 'petty_cash', zone)
    played.faceup = zone === 'discard'
    start(g)
    const before = g.frame()
    step(g, 'play', played)
    for (const seat of ['corp', 'runner'] as const) {
      const v = g.project(seat)
      const events = boardEvents(before[seat], v)
      assert.equal(v.corp.credits, before[seat].corp.credits + 2)
      assert.equal(v.corp.clicks, before[seat].corp.clicks - (zone === 'hand' ? 1 : 0))
      const movements = events.filter(e => e.kind !== 'effect')
      assert.deepEqual(movements.map(e => e.kind), ['play', 'resolve'])
      const [play, end] = movements
      const gain = events.find(e => e.kind === 'effect' && e.type === 'gain')!
      assert.deepEqual(gain.action, play.action)
      assert.ok(play.kind === 'play' && end.kind === 'resolve')
      assert.equal(play.zone, zone)
      assert.equal(play.uid, played.uid)
      assert.equal(end.uid, play.uid)
      assert.equal(end.destination, zone === 'hand' ? 'discard' : 'removed')
      assert.deepEqual(end.cause, { kind: 'card', id: played.id, uid: played.uid, playEvent: eventNumber(v, play) })
      assert.equal(eventCaption(v, end), undefined)
      const playLog = ['corp plays Petty Cash', 'corp gains 5 credits · Petty Cash']
      assert.deepEqual(newLogLines(before[seat], v), zone === 'hand' ? playLog : [
        'corp spends 1 click · Petty Cash', ...playLog, 'corp gains 1 click · Petty Cash',
      ])
      if (zone === 'discard') assert.equal(v.corp.other.at(-1)?.otherZone, 'removed')
      else assert.equal(v.corp.discard.at(-1)?.uid, played.uid)
      if (seat === 'runner') assert.ok(!JSON.stringify(v).includes(held.uid))
    }
  }
})

test('Delayed effects keep distinct plays of one copy after a private move and a restore', () => {
  const game = fixture(true)
  start(game)
  const event = add(game, 'in_the_groove')
  const { id, uid } = event
  // Resolve the same copy twice to exercise two surviving snapshots.
  exercise(game.operation(event, 0))
  game.log(L.event(L.card(game.runner.deck[0])), 'runner')
  exercise(game.operation(event, 0))
  game.move(event, 'hand')
  assert.notEqual(event.uid, uid)
  assert.equal(event.playEntry, undefined)
  let identities: string[] | undefined
  for (const [first, g] of [game, reopen(game)].entries()) {
    const modes = ['draw-1-card', 'gain-1-credit']
    exercise(g.install(add(g, 'cleaver')), d => {
      if (d.options[0].trigger === 'install') {
        const ids = semanticIds(d)
        if (first) assert.deepEqual(ids, identities)
        else identities = ids
        const offered = d.options.map(o => publicAction(g, o, ''))
        assert.deepEqual(offered.map(o => o.label), ['In the Groove · #1', 'In the Groove · #2'])
        assert.ok(!JSON.stringify(offered).includes(event.uid))
        return first
      }
      if (!d.effectChoices) return 0
      const mode = modes.shift()
      return d.options.findIndex(o => o.mode === mode)
    })
    assert.deepEqual(modes, [])
    for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
      const view = g.project(seat)
      const plays = view.events!.filter(e => e.kind === 'play' && e.uid === uid)
      assert.equal(plays.length, 2)
      assert.ok(plays.every(e => e.action?.uid === uid))
      assert.notEqual(plays[0].action?.key, plays[1].action?.key)
      if (first) plays.reverse()
      assert.deepEqual(view.logMessages!.slice(-2).map(e => e.action), plays.map(e => e.action))
      assert.deepEqual(view.logMessages!.slice(-2).map(e => e.cause),
        plays.map(e => ({ kind: 'card', id, uid, playAt: e.at })))
      if (seat === 'corp' || seat === 'spectator') assert.ok(!JSON.stringify(view).includes(event.uid))
    }
  }
})

test('Replaying Test Run lets the Runner choose which program returns to the top last after reconnecting', () => {
  const g = fixture(true)
  g.active = 'runner'
  g.runner.credits = 10
  install(g, 'same_old_thing')
  const event = add(g, 'test_run')
  add(g, 'corroder', 'discard')
  add(g, 'mimic', 'discard')
  start(g)
  const view = () => g.project('runner')
  const select = (id: string) => {
    const option = view().actions.find(a => a.id === id || a.label === id)
    assert.ok(option, id + ': ' + view().actions.map(a => a.label))
    g.apply('runner', option.key)
  }
  step(g, 'play', event)
  select('Heap')
  select('corroder')
  select('same_old_thing')
  select('Heap')
  step(g, 'credit')
  step(g, 'end-turn')
  const options = view().actions
  assert.deepEqual(options.map(a => a.card), [event.uid, event.uid])
  assert.match(options[0].triggerText!, /Corroder/)
  assert.match(options[1].triggerText!, /Mimic/)
  for (const [first, game] of [g, reopen(g)].entries()) {
    assert.deepEqual(game.project('runner').actions, options)
    game.apply('runner', options[first].key)
    const top = game.runner.deck.slice(0, 2).map(t => t.id)
    assert.deepEqual(top, first ? ['corroder', 'mimic'] : ['mimic', 'corroder'])
    assert.equal(game.rig.length, 0)
  }
})

test('A version 5 Test Run saved with a copy-based return mark still returns its program', () => {
  const g = fixture(true)
  Object.assign(g, { cardPoolVersion: 5 })
  g.active = 'runner'
  const event = add(g, 'test_run')
  const program = add(g, 'mimic', 'discard')
  start(g)
  step(g, 'play', event)
  g.apply('runner', g.project('runner').actions.find(a => a.label === 'Heap')!.key)
  assert.equal(program.marks['return:' + event.uid], g.serial)
  const restored = reopen(g)
  for (let i = 0; i < 3; i++) step(restored, 'credit')
  step(restored, 'end-turn')
  assert.equal(restored.runner.deck[0].id, 'mimic')
  assert.equal(restored.rig.length, 0)
})

test('Spin Doctor leaves the game before the Archives choice without trashing or exposing the selected cards', () => {
  const g = fixture()
  const spin = live(g, 'spin_doctor')
  const facedown = add(g, 'bellona', 'discard')
  const before = g.project('runner')
  let removed = false
  use(g, spin, d => {
    const v = g.project('runner')
    const [event] = boardEvents(before, v)
    assert.ok(event.kind === 'remove')
    assert.equal(event.uid, spin.uid)
    assert.equal(event.from, spin.server)
    assert.equal(v.corp.other[0].otherZone, 'removed')
    assert.equal(v.logCount, before.logCount)
    assert.deepEqual(boardEvents(v, g.project('runner')), [])
    removed = true
    return d.options.findIndex(o => o.card === facedown.uid)
  })
  assert.ok(removed)
  const after = g.project('runner')
  assert.ok(!JSON.stringify(after).includes(facedown.id))
  assert.deepEqual(boardEvents(before, after).map(e => e.kind), ['remove', 'shuffle'])
})

test('Spin Doctor reports one public batch without identifying either chosen copy, even when shuffling zero', () => {
  for (const count of [0, 2]) {
    const g = fixture(true)
    const spin = live(g, 'spin_doctor')
    const up = add(g, 'sprint', 'discard'), down = add(g, 'bellona', 'discard')
    up.faceup = true
    start(g)
    step(g, 'ability', spin)
    const before = g.project('runner')
    const action = before.events!.find(e => e.kind === 'remove' && e.uid === spin.uid)!.action
    assert.ok(action?.kind === 'ability' && action.uid === spin.uid)
    if (count) {
      step(g, 'select', up)
      assert.ok(!boardEvents(before, g.project('runner')).some(e => e.kind === 'shuffle'))
      step(g, 'select', down)
    } else step(g, 'choice')
    for (const seat of ['runner', 'corp', 'spectator', 'omni'] as const) {
      const v = g.project(seat)
      assert.equal(v.corp.deck, before.corp.deck + count)
      assert.equal(v.corp.discard.length, 2 - count)
      assert.deepEqual(v.events!.filter(e => e.kind === 'shuffle'), [{
        kind: 'shuffle', side: 'corp', source: spin.id, at: v.logCount, action,
        cause: { kind: 'card', id: spin.id, uid: spin.uid },
        ...(count ? { from: 'discard', count } : {}),
      }])
      if (seat === 'runner' || seat === 'spectator') assert.ok(!JSON.stringify(v).includes(down.id))
    }
  }
})

test('A mulligan uses its own event, while an unsuccessful search still shuffles the stack', () => {
  const g = fixture()
  step(g, 'mulligan')
  step(g, 'mulligan')
  const before = g.project('corp')
  assert.equal(before.events!.filter(e => e.kind === 'mulligan').length, 2)
  assert.ok(!before.events!.some(e => e.kind === 'shuffle'))
  g.active = 'runner'
  const deck = g.runner.deck.length
  exercise(g.operation(add(g, 'mutual_favor'), 0), pass)
  const after = g.project('corp')
  assert.equal(after.runner.deck, deck)
  const shuffles = boardEvents(before, after).filter(e => e.kind === 'shuffle')
  assert.equal(shuffles.length, 1)
  assert.equal(shuffles[0].source, 'mutual_favor')
  assert.equal(shuffles[0].from, undefined)
  assert.equal(shuffles[0].count, undefined)
})

test('Corporate Hospitality recovers the chosen facedown copy even when Archives stays the same size', () => {
  const g = fixture(true)
  const op = add(g, 'corporate_hospitality')
  const twin = add(g, 'bellona')
  const secret = add(g, 'bellona', 'discard')
  add(g, 'tithe', 'discard')
  start(g)
  step(g, 'play', op)
  const old = secret.uid
  const seats = (['corp', 'runner', 'spectator', 'omni'] as const).map(seat => [seat, g.project(seat)] as const)
  step(g, 'select', secret)
  assert.ok(g.corp.hand.includes(secret) && g.corp.hand.includes(twin))
  assert.notEqual(secret.uid, old)
  for (const [seat, before] of seats) {
    const after = g.project(seat)
    assert.equal(after.corp.discard.length, before.corp.discard.length)
    const events = boardEvents(before, after)
    assert.deepEqual(events.map(e => e.kind), ['recover', 'resolve'])
    const [move] = events
    assert.ok(move.kind === 'recover')
    assert.equal(move.source, op.id)
    assert.equal(move.handUid, seat === 'corp' || seat === 'omni' ? secret.uid : undefined)
    assert.ok(!JSON.stringify(events).includes(old))
  }
})

test('Deep Dive separates the resolving event from cards temporarily set aside for access', () => {
  const g = fixture()
  const event = add(g, 'deep_dive')
  g.active = 'runner'
  const before = g.project('runner')
  let sawAside = false
  exercise(g.operation(event, 0), d => {
    const v = g.project('runner')
    assert.equal(v.runner.other[0].otherZone, 'resolving')
    if (v.corp.other.length === 8) {
      sawAside = true
      assert.ok(v.corp.other.every(f => f.otherZone === 'aside'))
      assert.ok(boardEvents(before, v).some(e => e.kind === 'aside'))
      assert.ok(!boardEvents(before, v).some(e => e.kind === 'resolve' || e.kind === 'remove'))
    }
    return pass(d)
  })
  assert.ok(sawAside)
  assert.equal(g.corp.other.length, 0)
  const [end] = boardEvents(before, g.project('runner')).filter(e => e.kind === 'resolve')
  assert.equal(end.uid, event.uid)
  assert.equal(end.destination, 'discard')
})

test('SYNC Rerouting stays active for the Runner turn and enters Archives at the start of the next Corp turn', () => {
  const g = fixture()
  const lockdown = add(g, 'sync_rerouting')
  start(g)
  step(g, 'play', lockdown)
  for (const action of ['credit', 'credit', 'end-turn', 'select']) step(g, action)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  const v = g.project('runner')
  assert.equal(v.corp.other[0].otherZone, 'resolving')
  assert.ok(!v.events?.some(e => e.kind === 'resolve'))
  step(g, 'end-turn')
  const [end, turn, draw] = boardEvents(v, g.project('runner'))
  assert.ok(end.kind === 'resolve' && end.uid === lockdown.uid && end.destination === 'discard')
  assert.ok(turn.kind === 'turn' && turn.side === 'corp')
  assert.ok(draw.kind === 'draw' && !draw.uids)
})
