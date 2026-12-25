import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { playedMove } from '../../engine/playbackMove.ts'

test('Playback records the chosen order of turn-start abilities independently of menu order', () => {
  const corp = { ...decks['starter-corp'], cards: { csr_campaign: 6, public_health_portal: 6 } }
  const game = new Match('order', corp, decks['starter-runner'])
  for (let n = 0; n < 20; n++) {
    const v = game.project(game.actingSeat)
    if (v.reaction?.order) break
    const a = v.actions.find(a => a.kind === 'rez') ??
      v.actions.find(a => a.kind === 'play' && a.server === 'new' && !v.servers.some(s => s.root.some(f => f.id === a.id))) ??
      v.actions.find(a => a.kind === 'credit') ?? v.actions[0]
    game.apply(v.side, a.key)
  }
  const view = game.project('corp')
  assert.ok(view.reaction?.order)
  const orderKeys = ['csr_campaign', 'public_health_portal'].map(id => view.actions.find(a => a.id === id)!.key)
  const ordered = playedMove(view, orderKeys[0], { orderKeys })
  const reordered = { ...view, actions: view.actions.toReversed() }
  assert.deepEqual(playedMove(reordered, orderKeys[0], { orderKeys }), ordered)
  assert.notDeepEqual(playedMove(reordered, orderKeys[1], { orderKeys: orderKeys.toReversed() }), ordered)
})
