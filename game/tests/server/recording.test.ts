import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match as Game } from '../../engine.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { msg } from '../../engine/messages.ts'

test('Playback keeps the selected move through menu and language changes', () => {
  const game = new Game('offer', decks['starter-corp'], decks['starter-runner'])
  for (const s of ['corp', 'runner'] as const) game.apply(s, game.project(s).actions.find(a => a.kind === 'keep')!.key)
  const view = game.frame(false).corp
  const play = view.actions.find(a => a.kind === 'play')!
  const record = playedMove(view, play.key)
  view.actions.reverse()
  view.prompt = 'Que faire ?'
  for (const a of view.actions) {
    a.label = 'Choisir'
    a.terms = { effect: msg('Choose') }
    a.pickByTitle = true
    a.poolAfter = 12
  }
  assert.deepEqual(playedMove(view, play.key), record)
})
