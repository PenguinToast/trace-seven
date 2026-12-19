// Run by checkEffects in a fresh process. A codec may be imported before
// the game, but it cannot snapshot rules until the packs are assembled.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const [, , first, count, role] = process.argv
await import('../../' + first)
const { ruleIndex } = await import('../../engine/ruleIndex.ts')
if (role) {
  assert.throws(ruleIndex, /not been installed/)
  // Install a compound variant before pack assembly, independently in
  // each process. The reader changes the condition and initial payout.
  const { iceCards } = await import('../../engine/cards/ashes/ice.ts')
  const { gainThen, when } = await import('../../engine/cards/shared/ice.ts')
  const subs = iceCards.tyr.subs
  subs[1] = when(() => role === 'write', gainThen(role === 'write' ? 2 : 7, subs[1]))
}
await import('../../engine.ts')
const { registry } = await import('../../registry.ts')
const { PositionLinks } = await import('../../engine/restore/positionLinks.ts')
const { instruction } = new PositionLinks()
const { subroutines, discardEvents, damageOperations } = ruleIndex()
const rules = Object.values(registry)
assert.equal(damageOperations.length, rules.filter(r => r.damageThreat).length)
assert.deepEqual(discardEvents, new Set(rules.flatMap(r => r.discardTriggers ?? [])))
assert.equal(subroutines.size, Number(count))
for (const [sub, { ref }] of subroutines) {
  const value = instruction.write(sub)
  assert.deepEqual(value, { $subroutine: ref })
  assert.equal(instruction.read(value), sub)
}

if (role) {
  const { decks } = await import('../../catalog.ts')
  const { deal, restoreOffer } = await import('../../server/recording.ts')
  const { archiveStep, expandArchive, readStored } = await import('../../server/boardStorage.ts')
  const { playedMove } = await import('../../engine/playbackMove.ts')
  const match = { id: 'offline-check', branch: 0, seed: 'review', seats: {
    corp: { deck: { ...decks['starter-corp'], cards: { tyr: 12, hedge_fund: 8 } } },
    runner: { deck: { ...decks['starter-runner'], cards: { mantle: 12, self_modifying_code: 8 } } },
  } }
  if (role === 'write') {
    const game = deal(match)
    for (const kind of ['keep', 'keep', 'hedge_fund', 'tyr', 'credit', 'end-turn', 'mantle', 'mantle', 'run', 'rez', 'continue']) {
      const action = game.project(game.actingSeat).actions.find(a =>
        (a.kind === kind || a.kind === 'play' && a.id === kind) && (!a.server || a.server === 'hq'))
      assert.ok(action, kind)
      game.apply(game.actingSeat, action.key)
    }
    assert.equal(game.corp.credits, 2)
    assert.equal(game.decisionState().choice.choose, 'trash-runner-card')
    process.stdout.write(archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game).bytes)
  } else {
    const row = readStored(readFileSync(0))
    const base = expandArchive(row, 0)
    for (const fork of [0, 1]) {
      const game = restoreOffer(base, match, row)
      const view = game.project(game.actingSeat)
      const { key, card } = view.actions[fork]
      const move = playedMove(view, key)
      game.apply(game.actingSeat, key)
      const next = archiveStep({ frame: game.frame(false), menu: game.menu() }, move, 1, base, game)
      const saved = readStored(next.bytes)
      const restored = restoreOffer(expandArchive(saved, 1, base), match, saved)
      assert.equal(restored.corp.credits, 5)
      assert.equal(restored.rig.length, 1)
      assert.equal(restored.rig[0].uid, view.actions[1 - fork].card)
      assert.notEqual(restored.rig[0].uid, card)
    }
  }
}
