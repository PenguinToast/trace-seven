import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, decks, registerHistoricalPrint, validate } from '../../catalog.ts'
import { playbackTape, visibleMove } from '../../engine/playback.ts'
import { english } from '../../engine/messages.ts'
import { moveMessage, playedMove } from '../../engine/playbackMove.ts'
import { historicalMove } from '../../server/historicalMove.ts'
import { registry } from '../../registry.ts'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import type { View } from '../../types.ts'
import { Match } from '../../engine.ts'
import { replayFormatVersion } from '../../protocol.ts'
import { archiveStep, expandArchive, readStored } from '../../server/boardStorage.ts'
import { PositionLinks } from '../../server/positionLinks.ts'
import { importReplay } from '../../ui/table/importReplay.ts'
import printIds from './printIds.json' with { type: 'json' }

test('every historical print still has display metadata under its original ID', () => {
  for (const [id, code] of Object.entries(printIds)) {
    const card = cards[id]
    assert.ok(card?.title && card.art && card.type && card.side && card.id === id, id)
    if (!card.replayOnly) assert.equal(card.code, code, id + ' was reassigned')
  }
  for (const id of Object.getOwnPropertyNames(cards)) assert.ok(Object.hasOwn(printIds, id), 'Record new print ' + id)
})

test('retiring a print preserves old board and move references without admitting it to a new game', async () => {
  const game = new Match('retired', { ...decks['starter-corp'], cards: { hedge_fund: 20 } }, decks['starter-runner'])
  for (const side of ['corp', 'runner'] as const)
    game.apply(side, game.project(side).actions.find(a => a.kind === 'keep')!.key)
  const before = game.frame(false)
  const opening = archiveStep({ frame: before }, { kind: 'opening' }, 0)
  const move = { kind: 'play' as const, actor: 'corp' as const, card: { id: 'hedge_fund' } }
  game.apply('corp', before.corp.actions.find(a => a.kind === 'play')!.key)
  const after = game.frame(false)
  const row = archiveStep({ frame: after }, move, 1, opening.base)
  const tape = playbackTape({
    formatVersion: replayFormatVersion, version: 'old-catalog', branch: 0, perspective: 'corp',
    decisions: [], moves: [{ kind: 'opening' }, move], views: [before.corp, after.corp],
  })
  const file = new Blob([JSON.stringify(tape)])
  const old = Object.getOwnPropertyDescriptor(cards, 'hedge_fund')!
  try {
    for (const display of [cards.hedge_fund, 'sure_gamble']) {
      delete cards.hedge_fund
      registerHistoricalPrint(cards, 'hedge_fund', display)
      assert.equal(Object.keys(cards).includes('hedge_fund'), false)
      assert.deepEqual(cards.hedge_fund.formats, [])
      assert.ok(validate({ ...decks['starter-corp'], format: 'open', cards: { hedge_fund: 1 } })
        .some(error => error.includes('ineligible')))
      const archive = expandArchive(readStored(row.bytes), 1, expandArchive(readStored(opening.bytes), 0))
      assert.equal((archive.boards.corp.corp as View['corp']).hand[0].id, 'hedge_fund')
      const { tape } = await importReplay(file)
      assert.equal(tape.views[1].corp.hand[0].id, 'hedge_fund')
      assert.match(tape.decisions[1], new RegExp(cards.hedge_fund.title))
      assert.throws(() => new PositionLinks().piece.write({ ...game.corp.hand[0], card: cards.hedge_fund }), /card/)
    }
  } finally {
    Object.defineProperty(cards, 'hedge_fund', old)
  }
})

test('the same tag mode keeps its printed meaning in live and converted recordings', () => {
  for (const [id, label] of [
    ['bigger_picture', 'Give 1 tag'], ['seraph', 'Take 1 tag'],
    ['piranhas', 'Remove 1 tag'], ['valentao', 'Remove 1 tag'],
  ]) {
    const game = fixture()
    game.runner.tags = 1
    game.corp.credits = 20
    const flow = id === 'bigger_picture' ? game.play(add(game, id)) :
      id === 'seraph' ? registry.seraph.encounter!(game, live(game, id, 'hq')) : game.rez(install(game, id, 'rd'))
    const pending = flow.next()
    assert.ok(!pending.done)
    Reflect.set(game, 'current', pending.value)
    game.transcript.endStep()
    const actor = game.actingSeat
    const frame = game.frame(false)
    const view = frame[actor]
    const index = view.actions.findIndex(a => a.label === label)
    assert.ok(index >= 0)
    const { key } = view.actions[index]
    const move = playedMove(view, key, {}, actor, game.playbackMode(actor, key))
    assert.ok(move.kind === 'choice' && move.mode === 'tag')
    assert.equal(english(moveMessage(move)), cards[id].title + ' · ' + label)
    assert.deepEqual(visibleMove(move, actor === 'corp' ? 'runner' : 'corp'), { kind: 'private', actor })
    const menu = game.menu()
    const input = { choice: menu[index], route: [] }
    view.actions[index].label = 'Old button'
    assert.deepEqual(historicalMove({ frame, menu },
      { rev: 1, side: actor, key: JSON.stringify({ key, input }), label: null }), move)
  }
})
