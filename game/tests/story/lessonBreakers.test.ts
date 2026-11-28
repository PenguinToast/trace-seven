import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { missingKeeps } from '../../story/keep.ts'
import { runnerBreakers } from '../../story/lessonBreakers.ts'
import { course } from '../../story/course.ts'

test('Every permitted discard pair leaves a killer for Tithe, a fracter for Palisade and a decoder in reserve', () => {
  const { setup } = course.find(e => e.key === 'runnerBreakers')!
  assert.ok(setup && setup !== 'starter')
  let wins = 0
  for (let first = 0; first < 7; first++) {
    for (let second = first + 1; second < 7; second++) {
      const g: Match = new Match(runnerBreakers.seed, library[setup.enemyDeck], library[setup.deck], setup.mission)
      const breakers: string[] = []
      let rejected = false
      for (const step of runnerBreakers.steps) {
        const v = g.project(g.project('runner').decision)
        const a = step.pick(v)
        assert.ok(a, step.title || v.phase)
        if (step.keep) {
          assert.equal(a.discardCount, 2)
          const hand = v.runner.hand
          assert.equal(hand.length, 7)
          const discards = [hand[first].uid, hand[second].uid]
          if (missingKeeps(hand, discards, step.keep).length) {
            assert.ok(['carmen', 'unity'].includes(hand[first].id!))
            assert.equal(hand[first].id, hand[second].id)
            rejected = true
            break
          }
          g.apply(v.side, a.key, { discards })
        } else {
          if (a.dynamic === 'auto-pump-and-break') {
            const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === v.run?.ice)
            breakers.push(a.id + '/' + ice!.id)
          }
          g.apply(v.side, a.key)
        }
      }
      if (rejected) continue
      assert.deepEqual(breakers, ['carmen/tithe', 'cleaver/palisade'])
      assert.equal(g.winner, 'runner')
      assert.equal(g.runner.credits, 0)
      assert.equal(g.runner.hand.length, 4)
      assert.ok(g.runner.hand.some(p => p.id === 'unity'))
      wins++
    }
  }
  assert.equal(wins, 19)
})
