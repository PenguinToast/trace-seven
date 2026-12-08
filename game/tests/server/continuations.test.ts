import test from 'node:test'
import assert from 'node:assert/strict'
import { deflateSync, inflateSync } from 'node:zlib'
import { cards, decks } from '../../catalog.ts'
import type { Decision, Flow, Piece } from '../../engine/api.ts'
import { createRun, other } from '../../engine/state.ts'
import { archiveStep, expandArchive, readStored, verifyPosition, type ArchiveBase } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { Match as Game } from '../../engine.ts'
import { registry } from '../../engine/api.ts'
import { answerQuestion } from '../../engine/effects.ts'

const match: Match = {
  id: 'nested', title: 'Nested encounter', seed: 'interaction', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

function checkCommittedBid(bytes: Buffer, contest: 'psi' | 'trace', amount: number, actor: 'corp' | 'runner' = 'corp') {
  const raw = JSON.parse(inflateSync(bytes.subarray(3)).toString())
  assert.equal(raw.playback.credits, amount)
  assert.equal(JSON.stringify(raw.delta.engine).split(JSON.stringify({ $bid: actor })).length - 1, 1)
  assert.deepEqual(readStored(bytes).playback, { kind: 'bid', actor, contest, credits: amount })
  raw.playback.actor = other(actor)
  assert.throws(() => readStored(Buffer.concat([bytes.subarray(0, 3), deflateSync(JSON.stringify(raw))])), /incomplete/)
  raw.playback.actor = actor
  delete raw.playback.credits
  assert.throws(() => readStored(Buffer.concat([bytes.subarray(0, 3), deflateSync(JSON.stringify(raw))])), /incomplete/)
}

function encounter() {
  const game = deal(match)
  game.active = 'runner'
  game.serial = 2
  game.turn = 1
  game.corp.credits = game.runner.credits = 20
  function finish(flow: Flow) {
    let step = flow.next()
    while (!step.done) step = flow.next(0)
  }
  function ice(id: string, server: string) {
    const p: Piece = { uid: id, id, card: cards[id], owner: 'corp', zone: 'hand', installed: -1,
      marks: {}, counters: {}, rezzed: false, faceup: false }
    game.corp.hand.push(p)
    finish(game.install(p, server, Infinity))
    finish(game.rez(p))
    return p
  }
  const konjin = ice('konjin', 'rd')
  ice('doomscroll', 'hq')
  game.run = createRun('rd', { ice: konjin, phase: 'approach-ice', position: 1 })
  const program = game.encounterIce(konjin)
  return { game, program }
}

test('a Konjin bid changes only the commitment, and the run finishes once after a cold handoff', () => {
  const table: Match = {
    ...match,
    seats: {
      corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], cards: { konjin: 20 } } },
      runner: { ...match.seats.runner, deck: { ...decks['starter-runner'], cards: { cleaver: 20 } } },
    },
  }
  let game = deal(table)
  function take(kind: string, mode?: number) {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind &&
      (!a.server || a.server === 'hq') && (mode === undefined || a.mode === mode))
    assert.ok(action, kind)
    game.apply(side, action.key)
  }
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez']) take(kind)
  const record = () => ({ frame: game.frame(false), menu: game.menu() })
  const first = archiveStep(record(), { kind: 'opening' }, 0, undefined, game)
  const initial = expandArchive(readStored(first.bytes), 0)
  const uid = game.run!.ice!.uid
  for (const corp of [0, 1]) {
    game = restorePosition(initial, table)
    take('choice', corp)
    const move = { kind: 'bid' as const, actor: 'corp' as const, contest: 'psi' as const, credits: corp }
    const { bytes } = archiveStep(record(), move, 1, initial, game)
    checkCommittedBid(bytes, 'psi', corp)
    const saved = readStored(bytes)
    const base = expandArchive(saved, 1, initial)
    const { root, resolution } = base.state.engine!
    assert.deepEqual(root.currentAction, { kind: 'run' })
    assert.equal(root.responseBaseline, undefined)
    assert.ok(!('resolving' in root))
    assert.deepEqual(root.sealedBids, { corp })
    const premature = structuredClone(base)
    premature.state.engine!.root.sealedBids!.runner = 1
    assert.throws(() => restorePosition(premature, table), /psi commitments/)
    const aliased = structuredClone(base)
    aliased.state.engine!.resolution.choice = { choose: 'bid/psi' }
    assert.throws(() => restorePosition(aliased, table), /decision identity/)
    assert.deepEqual(resolution.choice, { choose: 'bid', contest: 'psi' })
    assert.deepEqual(resolution.active?.map(scope => 'mechanic' in scope && scope.mechanic), ['encounter', 'trigger'])
    assert.deepEqual(resolution.active?.[0].progress?.passing, { $server: 'hq' })
    assert.equal(resolution.active?.[1].progress?.event, 'encounter')
    assert.deepEqual(resolution.active?.[1].control?.source, { $source: uid })
    assert.doesNotMatch(JSON.stringify(saved.delta), /"resolution"|"currentAction"/)
    game = restorePosition(base, table)
    assert.equal(game.actingSeat, 'runner')
    take('choice', 2)
    assert.equal(game.corp.credits, 4 - corp)
    assert.equal(game.runner.credits, 3)
    take('jack-out')
    assert.equal(game.run, undefined)
    assert.equal(game.flags['action:run'], 1)
    assert.equal(game.flags.actions, 1)
  }
})

test('a split Runner bid settles once after the Corp has paid, across both psi and trace', () => {
  for (const [ice, contest] of [['konjin', 'psi'], ['winchester', 'trace']] as const) {
    const table: Match = {
      ...match,
      seats: {
        corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], cards: { [ice]: 20 } } },
        runner: { ...match.seats.runner, deck: { ...decks['starter-runner'], cards: { cleaver: 20 } } },
      },
    }
    let game = deal(table)
    const act = (kind: string, mode?: number) => {
      const side = game.actingSeat
      const action = game.project(side).actions.find(a => a.kind === kind &&
        (!a.server || a.server === 'hq') && (mode === undefined || a.mode === mode))
      assert.ok(action, kind)
      game.apply(side, action.key)
    }
    for (const cmd of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn']) act(cmd)
    game.corp.badPub = 1
    game.manualFunding.runner = true
    act('run')
    act('rez')
    if (contest === 'trace') act('continue')
    const before = game.corp.credits
    act('choice', 1)
    const record = () => ({ frame: game.frame(false), menu: game.menu() })
    const opening = archiveStep(record(), { kind: 'opening' }, 0, undefined, game)
    act('choice', 2)
    const { bytes } = archiveStep(record(), { kind: 'bid', contest, actor: 'runner', credits: 2 }, 1, opening.base, game)
    checkCommittedBid(bytes, contest, 2, 'runner')
    const row = readStored(bytes), base = expandArchive(row, 1, opening.base)
    verifyPosition(base, row)
    const funding = game.project('runner').funding
    assert.ok(funding)
    for (const runCredits of [1, 0]) {
      game = restorePosition(base, table)
      assert.deepEqual(game.project('runner').funding, funding)
      assert.equal(game.project('corp').funding, undefined)
      assert.ok(!game.project('corp').events?.some(e => e.kind === contest))
      assert.deepEqual([game.corp.credits, game.runner.credits, game.run?.credits], [before - 1, 5, 1])
      act('choice', runCredits)
      assert.deepEqual([game.corp.credits, game.runner.credits, game.run?.credits], [before - 1, 3 + runCredits, 1 - runCredits])
      assert.equal(game.project('runner').events?.filter(e => e.kind === contest).length, 1)
      assert.equal(game.sealedBids, undefined)
    }
  }
})

// Isolate the encounter so we can inspect its outcome before the run continues.
test('cold recovery inside Konjin keeps the bid sealed and returns from nested ice exactly once', t => {
  t.mock.method(Game.prototype, 'resume', () => assert.fail('replayed an input'))
  for (const bid of [1, 2]) {
    let { game, program } = encounter()
    const { credits: corp } = game.corp, { credits: runner, hand } = game.runner
    let base: ArchiveBase | undefined
    let result = program.next()
    const seen: string[] = []
    while (!result.done) {
      assert.ok(seen.length < 10)
      const decision: Decision = result.value
      Reflect.set(game, 'current', decision)
      game.transcript.endStep()
      const frame = game.frame(false)
      const rev = seen.length
      const move = rev === 0 ? { kind: 'opening' as const }
        : rev === 1 ? { kind: 'bid' as const, actor: 'corp' as const, contest: 'psi' as const, credits: 1 }
        : { kind: 'private' as const, actor: other(decision.side) }
      const { bytes } = archiveStep({ frame, menu: game.menu() }, move, rev, base, game)
      if (rev === 1) checkCommittedBid(bytes, 'psi', 1)
      const stored = readStored(bytes)
      base = expandArchive(stored, rev, base)
      verifyPosition(base, stored)
      // A deployment can rewrite how Konjin starts an encounter while
      // the Runner is bidding. The pending obligation already knows what
      // happens next. Neither entry point should be called on recovery.
      const waiting = decision.options[0].pickPurpose === 'psiBid' && decision.side === 'runner'
      const original = registry.konjin.encounter
      if (waiting) {
        const { choice, active } = base.state.engine!.resolution
        assert.deepEqual(choice, { choose: 'bid', contest: 'psi' })
        assert.ok(active?.some(a => 'mechanic' in a && a.mechanic === 'encounter'))
        assert.deepEqual(base.state.engine!.root.sealedBids, { corp: 1 })
        registry.konjin.encounter = () => assert.fail('restarted Konjin')
      }
      try {
        game = restorePosition(base, match)
      } finally {
        registry.konjin.encounter = original
      }
      assert.deepEqual(JSON.parse(JSON.stringify(game.frame(false))), JSON.parse(JSON.stringify(frame)))
      const current: Decision = Reflect.get(game, 'current')
      if (decision.options[0].pickPurpose === 'psiBid') {
        seen.push(decision.side)
        assert.equal(game.corp.credits, corp)
        assert.equal(game.runner.credits, runner)
        if (decision.side === 'runner') {
          assert.deepEqual(game.sealedBids, { corp: 1 })
          assert.ok(!frame.runner.events?.some(e => e.kind === 'psi'))
          assert.doesNotMatch(JSON.stringify(base.boards.runner), /sealedBids|corpBid/)
        }
        result = answerQuestion(current, decision.side === 'corp' ? 1 : bid)
      } else {
        seen.push(game.run!.ice!.id)
        result = answerQuestion(current, decision.phase === 'encounter-ice'
          ? decision.options.findIndex(o => o.kind === 'continue') : 0)
      }
    }
    assert.deepEqual(seen, bid === 1 ? ['corp', 'runner'] : ['corp', 'runner', 'konjin', 'doomscroll'])
    assert.equal(game.run!.ice!.id, 'konjin')
    assert.equal(game.sealedBids, undefined)
    assert.equal(game.runner.tags, bid === 1 ? 0 : 1)
    assert.equal(game.runner.hand.length, hand.length - (bid === 1 ? 0 : 1))
    assert.equal(game.corp.credits, corp - 1)
    assert.equal(game.runner.credits, runner - bid)
    assert.equal(game.project('runner').events?.filter(e => e.kind === 'psi').length, 1)
  }
})

test('Winchester retains its printed trash effect across cold restores at both trace bids and target selection', () => {
  const table: Match = {
    ...match,
    seats: {
      corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], cards: { winchester: 20 } } },
      runner: { ...match.seats.runner, deck: { ...decks['starter-runner'], cards: { cleaver: 20 } } },
    },
  }
  let game = deal(table)
  const act = (kind: string) => {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a =>
      a.kind === kind && (!a.server || a.server === 'hq') && (kind !== 'choice' || a.mode === 1))
    assert.ok(action, kind)
    game.apply(side, action.key)
  }
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'play', 'run', 'rez', 'continue']) act(kind)
  const target = game.rig[0].uid
  let base: ArchiveBase | undefined
  for (const [rev, side] of (['corp', 'runner', 'corp'] as const).entries()) {
    assert.equal(game.actingSeat, side)
    const frame = game.frame(false)
    if (rev < 2) assert.equal(frame[side].traceBid?.base, 4)
    else assert.equal(frame.corp.actions[0].card, target)
    const move = rev ? { kind: 'bid' as const, actor: other(side), contest: 'trace' as const, credits: 1 }
      : { kind: 'opening' as const }
    const { bytes } = archiveStep({ frame, menu: game.menu() }, move, rev, base, game)
    if (rev === 1) checkCommittedBid(bytes, 'trace', 1)
    const stored = readStored(bytes)
    assert.deepEqual(stored.playback, move)
    base = expandArchive(stored, rev, base)
    verifyPosition(base, stored)
    if (rev < 2) {
      const { choice, selection } = base.state.engine!.resolution
      assert.deepEqual(choice, { choose: 'bid', contest: 'trace' })
      assert.deepEqual(selection, {
        origin: { print: 'winchester', arrow: 1 }, subject: { $piece: game.run!.ice!.uid }, base: 4,
        ...(rev && { corp: 1 }),
      })
    }
    game = restorePosition(base, table)
    assert.deepEqual(game.frame(false)[side].actions, frame[side].actions)
    act(rev < 2 ? 'choice' : 'select')
  }
  assert.deepEqual(game.runner.discard.map(p => p.uid), [target])
  assert.equal(game.project('corp').traceBid?.base, 3)
  assert.equal(game.runner.credits, 1)
  assert.equal(game.corp.credits, 2)
})

test('resuming an offered priority window skips the deal and any new Smart timing decision', t => {
  const original = deal(match)
  assert.deepEqual(original.decisionState().choice, { choose: 'mulligan' })
  for (const side of ['corp', 'runner'] as const) original.apply(side, 'windows')
  for (const side of ['corp', 'runner'] as const)
    original.apply(side, original.project(side).actions.find(a => a.kind === 'keep')!.key)
  const frame = original.frame(false)
  assert.equal(frame.corp.phase, 'start-window')
  const { bytes } = archiveStep({ frame, menu: original.menu() }, { kind: 'opening' }, 0, undefined, original)
  const base = expandArchive(readStored(bytes), 0)
  const { resolution } = base.state.engine!
  assert.deepEqual(resolution.choice, { choose: 'paid-ability' })
  assert.deepEqual(resolution.active?.map(a => 'mechanic' in a && a.mechanic), ['turn-start'])
  assert.equal(resolution.selection?.state.window, 'start-window')
  const invalid = structuredClone(base)
  invalid.state.engine!.resolution.selection!.state.passes = 2
  assert.throws(() => restorePosition(invalid, match), /progress/)
  const rules = Game.prototype as unknown as { match(): never; priorityStep(): never }
  t.mock.method(rules, 'match', () => assert.fail('restarted the match'))
  const timing = t.mock.method(rules, 'priorityStep', () => assert.fail('reconsidered an offered window'))
  const restored = restorePosition(base, match)
  assert.deepEqual(restored.menu(), original.menu())
  assert.deepEqual(restored.frame(false).corp.actions, frame.corp.actions)
  timing.mock.restore()
  const pass = frame.corp.actions.find(a => a.kind === 'continue')!
  for (const game of [original, restored]) game.apply('corp', pass.key)
  assert.equal(restored.actingSeat, 'runner')
  assert.deepEqual(restored.frame(false), original.frame(false))
})

test('after cold recovery, Measured Response reopens a passed draw only if damage lands', () => {
  const table: Match = {
    ...match,
    seats: {
      corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], cards: { measured_response: 20 } } },
      runner: { ...match.seats.runner, deck: { ...decks['starter-runner'], cards: { stoneship_chart_room: 20 } } },
    },
  }
  const game = deal(table)
  game.runner.credits = 8
  game.runner.points = game.runner.extraPoints = 4
  game.runner.tags = 1
  game.flags.success = 1
  game.corp.credits = 15
  assert.ok(game.install(game.runner.hand[0], undefined, Infinity).next().done)
  for (const kind of ['keep', 'keep', 'continue', 'play']) {
    const side = game.actingSeat
    const action = game.project(side).actions.find(a => a.kind === kind)
    assert.ok(action, kind)
    game.apply(side, action.key)
  }
  const frame = game.frame(false)
  const { bytes } = archiveStep({ frame, menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  const prevented = restorePosition(base, table)
  prevented.apply('runner', frame.runner.actions[0].key)
  assert.equal(prevented.runner.hand.length, 4)
  assert.equal(prevented.actingSeat, 'corp')

  const damaged = restorePosition(base, table)
  damaged.apply('runner', frame.runner.actions[1].key)
  assert.equal(damaged.runner.hand.length, 0)
  assert.equal(damaged.actingSeat, 'runner')
  assert.ok(damaged.project('runner').actions.some(a => a.abilityMode === 'draw'))
})
