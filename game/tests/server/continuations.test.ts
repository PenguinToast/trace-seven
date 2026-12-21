import test from 'node:test'
import assert from 'node:assert/strict'
import { inflateSync } from 'node:zlib'
import { cards, decks } from '../../catalog.ts'
import { Piece, type Decision, type Flow } from '../../engine/api.ts'
import { createRun, other } from '../../engine/state.ts'
import { archiveStep, expandArchive, readStored, verifyPosition, type ArchiveBase } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { Match as Game } from '../../engine.ts'
import { registry } from '../../engine/api.ts'
import { answerQuestion } from '../../engine/effects.ts'
import type { Allocation } from '../../engine/payments.ts'
import { add, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

const match: Match = {
  id: 'nested', title: 'Nested encounter', seed: 'interaction', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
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
    const p = new Piece({ uid: id, id, card: cards[id], owner: 'corp', zone: 'hand', installed: -1,
      marks: {}, counters: {} })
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

test('partly resolved printed arrows survive a change to the code that starts them', t => {
  for (const [id, ordinal] of [['tyr', 2], ['tributary', 1]] as const) {
    const game = deal(match)
    const ice = live(game, id, 'rd')
    const program = install(game, 'cleaver')
    const extra = add(game, 'palisade')
    game.active = 'runner'
    game.run = createRun('rd', { ice, phase: 'encounter-ice', position: 1 })
    const sub = game.subs(ice)[ordinal - 1]
    const first = game.fireSub(ice, sub).next()
    assert.ok(!first.done)
    Reflect.set(game, 'current', first.value)
    game.transcript.endStep()
    const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
    const base = expandArchive(readStored(bytes), 0)
    const owner = base.state.engine!.resolution.active!.at(-1)!
    assert.ok('card' in owner && owner.card === id)
    assert.equal(owner.progress?.arrow, undefined)
    t.mock.method(sub, 'effect', () => assert.fail('re-entered the original subroutine'))
    const restored = restorePosition(base, match)
    assert.equal(Reflect.get(restored.decisionState().active.at(-1)!.state, 'arrow'), ordinal)
    const decision: Decision = Reflect.get(restored, 'current')
    if (id === 'tyr') {
      const credits = restored.corp.credits
      assert.ok(answerQuestion(decision, decision.options.findIndex(a => a.card === program.uid)).done)
      assert.equal(restored.runner.discard.filter(p => p.uid === program.uid).length, 1)
      assert.equal(restored.corp.credits, credits + 3)
    } else {
      const cards = restored.corp.hand.length
      const installIce = answerQuestion(decision, decision.options.findIndex(a => a.label === 'No'))
      assert.ok(!installIce.done)
      assert.equal(restored.corp.hand.length, cards)
      const destination = answerQuestion(installIce.value, installIce.value.options.findIndex(a => a.card === extra.uid))
      assert.ok(!destination.done)
      assert.ok(answerQuestion(destination.value, 0).done)
      assert.ok(restored.servers.some(s => s.id !== 'rd' && s.ice.some(p => p.id === extra.id)))
    }
  }
})

test('a rezzed card keeps its saved activation while reacting to its own trash', () => {
  const game = deal(match)
  game.active = 'runner'
  const source = live(game, 'vaporframe_fabricator')
  const target = add(game, 'ice_wall')
  start(game)
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === source.server)!.key)
  step(game, 'continue')
  game.apply('runner', game.project('runner').actions.find(a => a.access === 'trash')!.key)
  assert.equal(source.zone, 'discard')

  function archive(g: Game) {
    const { bytes } = archiveStep({ frame: g.frame(false), menu: g.menu() }, { kind: 'opening' }, 0, undefined, g)
    return expandArchive(readStored(bytes), 0)
  }
  const base = archive(game)
  const restored = restorePosition(base, match)
  assert.deepEqual(archive(restored).state.engine, base.state.engine)
  step(restored, 'select', target)
  restored.apply('corp', restored.project('corp').actions.find(a => a.server === 'hq')!.key)
  assert.ok(restored.servers.some(site => site.id === 'hq' && site.ice.some(p => p.id === target.id)))
})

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
  let runner: ArchiveBase['boards']['runner'] | undefined
  for (const corp of [0, 1]) {
    game = restorePosition(initial, table)
    take('choice', corp)
    const move = { kind: 'bid' as const, actor: 'corp' as const, contest: 'psi' as const, credits: corp }
    const { bytes } = archiveStep(record(), move, 1, initial, game)
    const saved = readStored(bytes)
    assert.deepEqual(saved.playback, move)
    // A private delta is usable as written, without interpreting the move.
    assert.deepEqual(saved.delta, JSON.parse(inflateSync(bytes.subarray(3)).toString()).delta)
    const base = expandArchive(saved, 1, initial)
    if (runner) assert.deepEqual(base.boards.runner, runner)
    runner = base.boards.runner
    const { root, resolution } = base.state.engine!
    assert.deepEqual(root.currentAction, { kind: 'run' })
    assert.equal(root.responseBaseline, undefined)
    assert.ok(!('resolving' in root))
    assert.ok(!('sealedBids' in root))
    assert.deepEqual(resolution.selection, { corp })
    const premature = structuredClone(base)
    premature.state.engine!.resolution.selection!.runner = 1
    assert.throws(() => restorePosition(premature, table), /progress for \/bid\/psi/)
    const aliased = structuredClone(base)
    aliased.state.engine!.resolution.choice = { choose: 'bid/psi' }
    assert.throws(() => restorePosition(aliased, table), /decision identity/)
    assert.deepEqual(resolution.choice, { choose: 'bid', contest: 'psi' })
    assert.deepEqual(resolution.active?.map(scope => 'mechanic' in scope && scope.mechanic), ['encounter', 'trigger'])
    assert.deepEqual(resolution.active?.[0].progress?.passing, { $server: 'hq' })
    assert.equal(resolution.active?.[1].progress?.event, 'encounter')
    // No public effect of the ability has resolved. A private bid must
    // neither create a new public cursor nor change the Runner's view.
    const source = resolution.active![1].control!.source as { $source: string; action: { key: string; kind: string } }
    assert.equal(source.$source, uid)
    assert.equal(source.action.kind, 'ability')
    const action = { ...source.action, id: 'konjin', uid }
    assert.doesNotMatch(JSON.stringify(saved.delta), /"active"|"currentAction"/)
    game = restorePosition(base, table)
    assert.equal(game.actingSeat, 'runner')
    take('choice', 2)
    for (const side of ['corp', 'runner'] as const) {
      const v = game.project(side)
      const bid = v.events!.findLast(e => e.kind === 'psi')!
      const cause = v.logMessages!.at(bid.at - v.logCount! - 1)!.cause
      assert.deepEqual(cause, { kind: 'card', id: 'konjin', uid })
      assert.deepEqual(bid.action, action)
    }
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
        corp: { ...match.seats.corp, deck: { ...decks['starter-corp'], identity: 'gamenet_where_dreams_are_real', cards: { [ice]: 20 } } },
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
    // Equal amounts deliberately make a swapped payer look affordable.
    act('choice', 2)
    const record = () => ({ frame: game.frame(false), menu: game.menu() })
    const opening = archiveStep(record(), { kind: 'opening' }, 0, undefined, game)
    act('choice', 2)
    const move = { kind: 'bid', contest, actor: 'runner', credits: 2 } as const
    const { bytes } = archiveStep(record(), move, 1, opening.base, game)
    const row = readStored(bytes), base = expandArchive(row, 1, opening.base)
    verifyPosition(base, row)
    assert.deepEqual(row.playback, move)
    assert.equal(base.state.engine!.resolution.active!.at(-1)!.progress!.runner, 2)
    const print = registry[ice]
    const { psi, traces } = print
    try {
      delete print.psi
      delete print.traces
      assert.throws(() => restorePosition(base, table), /printed psi|printed trace/)
    } finally {
      if (psi) print.psi = psi
      if (traces) print.traces = traces
    }
    const allocation = game.decisionState().selection as Allocation
    // The contest supplies the payer, amount and kind. Only the sources
    // and allocations belong to the funding decision on disk.
    assert.equal(base.state.engine!.resolution.selection!.payment, undefined)
    const duplicate = structuredClone(base)
    duplicate.state.engine!.resolution.selection!.payment = { purpose: contest, side: 'corp', amount: 2 }
    assert.throws(() => restorePosition(duplicate, table), /duplicate bid funding/)
    const invalid = structuredClone(base)
    const progress = invalid.state.engine!.resolution.active!.at(-1)!.progress!
    delete progress.runner
    assert.throws(() => restorePosition(invalid, table), /progress for psi|committed bid|funding/)
    for (const change of [{ side: 'corp' }, { amount: 1 }, { purpose: 'cost' }]) {
      const correct = allocation.payment
      allocation.payment = Object.assign({}, correct, change)
      assert.throws(() => archiveStep(record(), { kind: 'opening' }, 0, undefined, game), /funding|allocation/)
      allocation.payment = correct
    }
    const funding = game.project('runner').funding
    assert.ok(funding)
    for (const runCredits of [1, 0]) {
      game = restorePosition(base, table)
      assert.deepEqual(game.project('runner').funding, funding)
      assert.equal(game.project('corp').funding, undefined)
      assert.ok(!game.project('corp').events?.some(e => e.kind === contest))
      assert.deepEqual([game.corp.credits, game.runner.credits, game.run?.credits], [before - 2, 5, 1])
      // The contest belongs to the Corp. GameNET collects once at debit, including after a cold load.
      act('choice', runCredits)
      assert.deepEqual([game.corp.credits, game.runner.credits, game.run?.credits], [before - 1, 3 + runCredits, 1 - runCredits])
      assert.equal(game.project('runner').events?.filter(e => e.kind === contest).length, 1)
      assert.ok(!game.decisionState().active.some(a => 'mechanic' in a.owner && a.owner.mechanic === contest))
    }

    // Spending the run credit causes a new Corp decision *after* the
    // Runner's debit. Resuming that decision must never ask or charge again.
    game = restorePosition(base, table)
    live(game, 'shackleton_grid', 'hq')
    act('choice', 1)
    assert.equal(game.decisionState().choice.card, 'shackleton_grid')
    const interrupted = archiveStep(record(), { kind: 'opening' }, 0, undefined, game)
    const corrupt = structuredClone(interrupted.base)
    const pending = corrupt.state.engine!.resolution.active!.find(a => 'mechanic' in a && a.mechanic === contest)!
    if (contest === 'psi') pending.progress!.payer = 'corp'
    else delete pending.progress!.runner
    assert.throws(() => restorePosition(corrupt, table), /payment reaction/)
    game = restorePosition(interrupted.base, table)
    assert.deepEqual([game.corp.credits, game.runner.credits, game.run?.credits], [before - 1, 4, 0])
    const decline = game.project('corp').actions.find(a => a.label === 'No')
    assert.ok(decline)
    game.apply('corp', decline.key)
    assert.deepEqual([game.corp.credits, game.runner.credits, game.run?.credits], [before - 1, 4, 0])
    assert.equal(game.project('runner').events?.filter(e => e.kind === contest).length, 1)
    assert.ok(!game.decisionState().active.some(a => 'mechanic' in a.owner && a.owner.mechanic === contest))
  }
})

test('a nested psi interrupts two split bids without taking either payment twice', t => {
  // Exercise a future card combination with today's mechanics. The Corp
  // can spend card credits on a bid, and the Grid starts a copied psi game
  // when the Runner spends run credits. The inner game uses zero bids.
  const harvester = registry.cybersand_harvester
  const creditFor = harvester.creditFor
  const grid = registry.shackleton_grid.on!
  const reaction = grid.spendOutside
  t.after(() => { harvester.creditFor = creditFor; grid.spendOutside = reaction })
  harvester.creditFor = () => true
  grid.spendOutside = registry.konjin.encounter!
  let { game, program } = encounter()
  const bank = live(game, 'cybersand_harvester')
  live(game, 'shackleton_grid', 'rd')
  bank.counters.credit = game.run!.credits = 1
  game.manualFunding.corp = game.manualFunding.runner = true
  const pools = [game.corp.credits, game.runner.credits]
  let step = program.next()
  for (const [index, kind] of ['bid', 'bid', 'funding-source', 'funding-source', 'bid', 'bid'].entries()) {
    assert.ok(!step.done)
    Reflect.set(game, 'current', step.value)
    game.transcript.endStep()
    const frame = game.frame(false)
    const { bytes } = archiveStep({ frame, menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
    const base = expandArchive(readStored(bytes), 0)
    const { choice, active, selection } = base.state.engine!.resolution
    assert.equal(choice.choose, kind)
    assert.equal(step.value.side, index % 2 ? 'runner' : 'corp')
    if (index === 2 || index === 3) {
      assert.equal(active!.at(-1)?.progress?.payer, step.value.side)
      assert.ok(!selection!.payment)
      const wrong = structuredClone(base)
      wrong.state.engine!.resolution.active!.at(-1)!.progress!.payer = other(step.value.side)
      assert.throws(() => restorePosition(wrong, match), /funding/)
    }
    if (index >= 4) {
      const outer = active!.find(a => 'mechanic' in a && a.mechanic === 'psi')!.progress!
      assert.deepEqual([outer.corp, outer.runner, outer.payer], [1, 1, 'runner'])
      assert.equal(selection?.corp, index === 5 ? 0 : undefined)
      assert.doesNotMatch(JSON.stringify(base.state.engine), /outerBids|sealedBids/)
      assert.ok(!frame.runner.events?.some(e => e.kind === 'psi'))
    }
    game = restorePosition(base, match)
    step = answerQuestion(Reflect.get(game, 'current'), index < 2 ? 1 : 0)
  }
  assert.ok(step.done)
  assert.deepEqual([game.corp.credits, game.runner.credits], pools)
  assert.equal(game.run?.credits, 0)
  assert.equal(game.installed('corp').find(p => p.uid === bank.uid)?.counters.credit, 0)
  assert.deepEqual(game.project('runner').events?.flatMap(e => e.kind === 'psi' ? [[e.corp, e.runner]] : []), [[0, 0], [1, 1]])
})

// Isolate the encounter so we can inspect its outcome before the run continues.
test('cold recovery inside Konjin keeps the bid sealed and returns from nested ice exactly once', () => {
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
        assert.equal(base.state.engine!.resolution.selection?.corp, 1)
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
          assert.equal(Reflect.get(game.decisionState().selection, 'corp'), 1)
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
