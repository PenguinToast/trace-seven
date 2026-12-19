import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { english } from '../../engine/messages.ts'
import { packBoard } from '../../engine/playback.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { privateBoard } from '../../server/model.ts'
import { reopen } from '../engine/restore.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'

for (const server of ['rd', 'hq']) test(`A blocked steal in ${server} stays private, including after restore`, () => {
  const p = sample('runner', x => x)
  p.servers = []
  const from = server === 'hq' ? 'hand' : 'deck'
  p.corp[from] = ['bellona']
  p.runner.credits = 4
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!.key)
  step(game, 'continue')
  for (const g of [game, reopen(game)]) {
    const v = g.project('runner')
    const uid = v.focus!.uid
    const blocked = v.unavailable![uid].find(a => a.access === 'steal')!
    assert.equal(english(blocked.terms.cost!), '5₡')
    assert.deepEqual(blocked.reason, v.pickHintMessage)
    const masked = privateBoard(v, 'runner')
    assert.notEqual(masked.focus!.uid, uid)
    assert(!JSON.stringify(masked).includes(uid))
    assert.deepEqual(masked.unavailable![masked.focus!.uid], [blocked])
    assert(!('key' in blocked))
    assert.deepEqual(v.actions.map(a => a.access), ['leave'])
    assert(!Object.hasOwn(packBoard(v), 'unavailable'))
    assert(!g.project('corp').unavailable?.[uid]?.some(a => a.access))
    assert(!g.project('spectator').unavailable)
    g.apply('runner', v.actions[0].key)
    assert.equal(g.runner.credits, 4)
    assert.equal(g.corp[from][0].id, 'bellona')
  }
})
