import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, decks } from '../../catalog.ts'
import type { Decision, Flow, Piece } from '../../engine/api.ts'
import { createRun } from '../../engine/state.ts'
import { archiveStep, expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { Game } from '../../server/rules.ts'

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
  Reflect.set(game, 'program', program)
  return { game, program }
}

// Use a real suspended stack. The caller is an encounter, not a full
// match, so its final return can be inspected before the run continues.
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
      game = restorePosition(base, match)
      assert.deepEqual(JSON.parse(JSON.stringify(game.frame(false))), JSON.parse(JSON.stringify(frame)))
      program = Reflect.get(game, 'program')
      if (decision.options[0].pickPurpose === 'psiBid') {
        seen.push(decision.side)
        assert.equal(game.corp.credits, corp)
        assert.equal(game.runner.credits, runner)
        if (decision.side === 'runner') {
          assert.deepEqual(game.sealedBids, { corp: 1 })
          assert.ok(!frame.runner.events?.some(e => e.kind === 'psi'))
          assert.doesNotMatch(JSON.stringify(base.boards.runner), /sealedBids|corpBid/)
        }
        result = program.next(decision.side === 'corp' ? 1 : bid)
      } else {
        seen.push(game.run!.ice!.id)
        result = program.next(decision.phase === 'encounter-ice'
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
