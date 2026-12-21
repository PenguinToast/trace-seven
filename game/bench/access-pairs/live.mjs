// Check whether the offline recommendation survives the server's seat
// projection, signed choices and persisted memory on both Adam deals.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import test from 'node:test'
import { gunzipSync } from 'node:zlib'
import { decide } from '../../ai.ts'
import { restorePlayback } from '../../engine/playback.ts'
import { levels } from '../../protocol.ts'
import { playBotTurn } from '../../server/botTurn.ts'
import { matchStore } from '../../server/matchStore.ts'
import { seatView } from '../../server/model.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from '../../tests/server/testServer.ts'
import { skirmish } from '../skirmish.ts'

const manifest = new URL('../sequences/deals.jsonl.gz', import.meta.url)
const deals = gunzipSync(readFileSync(manifest)).toString().trim().split('\n').map(JSON.parse)
const menu = view => JSON.parse(JSON.stringify(view.actions.map(({ key, ...offer }) => offer)))
const previous = process.env.PREVIOUS_GAME
  ? await import(resolve(process.env.PREVIOUS_GAME, 'engine/playback.ts')) : undefined

for (const name of ['bonus-iris-bonus-adam-0', 'reboot-precon-22-reboot-precon-14-0']) {
  const seed = 'multirun-proof-v1-' + name
  test(name, async t => {
    const decks = deals.find(d => d.seed === seed)
    const decisions = []
    const expected = skirmish(seed, decks, { corp: decide, runner: decide }, 'hard', false, {
      observe(_, v, pick) {
        decisions.push({ side: v.side, menu: menu(v), phase: v.phase,
          index: v.actions.findIndex(a => a.key === pick.action.key) })
      },
    })
    const { db } = await testDB(t)
    await db.query(gameSchema)
    let store = matchStore(db)
    const { id } = await store.create({
      corp: { owner: 'player', name: 'Corp', ready: true, deck: decks.corp },
      runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks.runner },
    }, 'Skirmish', { level: levels.indexOf('hard'), seed })

    let reloads = 0, runner = 0
    for (const { side, menu: offers, phase, index } of decisions) {
      if (side === 'runner' && phase === 'movement') {
        store = matchStore(db)
        reloads++
      }
      const match = await store.get('matches', id), head = await store.head(match)
      const live = seatView(head.frame, side)
      assert.equal(live.decision, side)
      assert.equal(live.phase, phase)
      assert.deepEqual(menu(live), offers, 'decision ' + head.decisionNumber)
      const key = live.actions[index].key
      if (side === 'corp') await store.move(match, side, key)
      else {
        const checked = { ...store, move(m, s, chosen, plan) {
          assert.equal(chosen, key, 'decision ' + head.decisionNumber)
          return store.move(m, s, chosen, plan)
        } }
        const result = await playBotTurn({ store: checked, online: () => true, changed: async () => {} },
          { match, head, side })
        assert.ok(result?.moved)
        runner++
      }
    }
    const match = await store.get('matches', id)
    const final = (await store.head(match)).frame.runner
    assert.equal(match.winner, expected.winner)
    assert.equal(final.runner.points, expected.runnerPoints)
    assert.equal(final.corp.points, expected.corpPoints)
    for (const perspective of ['runner', 'corp', 'omni']) {
      const file = await store.playback(match, 'corp', perspective)
      for (const read of [restorePlayback, previous?.restorePlayback].filter(Boolean)) {
        const tape = read(file)
        assert.equal(tape.views.length, decisions.length + 1)
        assert.equal(tape.views.at(-1).winner, expected.winner)
        if (perspective === 'runner') decisions.forEach(({ side }, index) => {
          if (side === 'corp') assert.equal(tape.moves[index + 1].kind, 'private')
        })
      }
    }
    t.diagnostic(JSON.stringify({ runner, reloads, ...expected }))
  })
}
