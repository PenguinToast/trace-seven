import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, decks } from '../../catalog.ts'
import type { Decision, Flow, Piece } from '../../engine/api.ts'
import { createRun, other } from '../../engine/state.ts'
import { archiveStep, expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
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
      const move = rev ? { kind: 'private' as const, actor: decision.side } : { kind: 'opening' as const }
      const { bytes } = archiveStep({ frame, menu: game.menu() }, move, rev, base, game)
      base = expandArchive(readStored(bytes), rev, base)
      // A deployment can rewrite how Konjin starts an encounter while
      // the Runner is bidding. The pending obligation already knows what
      // happens next. Neither entry point should be called on recovery.
      const waiting = decision.options[0].pickPurpose === 'psiBid' && decision.side === 'runner'
      const original = registry.konjin.encounter
      if (waiting) {
        const { waiting, consequences } = base.state.engine!.resolution
        assert.deepEqual(waiting, { rule: 'psi:bid', p: { $piece: game.run!.ice!.uid }, waitingFor: 'runner' })
        assert.equal(consequences, undefined)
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
    const move = rev ? { kind: 'private' as const, actor: other(side) } : { kind: 'opening' as const }
    const { bytes } = archiveStep({ frame, menu: game.menu() }, move, rev, base, game)
    base = expandArchive(readStored(bytes), rev, base)
    if (rev < 2) {
      const { waiting } = base.state.engine!.resolution
      assert.deepEqual(waiting, {
        rule: 'trace:bid', id: 'winchester:program', p: { $piece: game.run!.ice!.uid }, base: 4,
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
  const stages = (game: Game) => game.pendingEffects().map(e => [e.effect, e.stage])
  assert.deepEqual(stages(original), [['opening', 'keep-hand']])
  for (const side of ['corp', 'runner'] as const) original.apply(side, 'windows')
  for (const side of ['corp', 'runner'] as const)
    original.apply(side, original.project(side).actions.find(a => a.kind === 'keep')!.key)
  const frame = original.frame(false)
  assert.equal(frame.corp.phase, 'start-window')
  assert.deepEqual(stages(original).filter(([rule]) => rule === 'priority'), [['priority', 'paid-ability']])
  const { bytes } = archiveStep({ frame, menu: original.menu() }, { kind: 'opening' }, 0, undefined, original)
  const base = expandArchive(readStored(bytes), 0)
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
