import test from 'node:test'
import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { Match } from '../../engine.ts'
import { getChapter } from '../../story/index.ts'
import { corpIntro, corpGame } from '../../story/lessonCorp.ts'
import type { Lesson } from '../../story/lessons.ts'

function playLesson(lesson: Lesson, chapter?: number, saveCredit = false) {
  const c = chapter ? getChapter(chapter) : undefined
  const g = new Match(
    lesson.seed,
    library[c?.deck ?? 'starter-corp'],
    library[c?.enemyDeck ?? 'starter-runner'],
    c && { mission: c.mission, setup: lesson.setup },
  )
  for (const [i, step] of lesson.steps.entries()) {
    const v = g.project(g.project('corp').decision)
    const action = saveCredit && step.alternatives
      ? v.actions.find(a => a.kind === 'credit' && step.alternatives!(a, v))
      : step.pick(v)
    assert.ok(action, lesson.seed + ' step ' + (i + 1) + ' · ' + v.phase)
    assert.equal(!!(step.title && step.text), v.side === 'corp')
    if (lesson === corpIntro && action.id === 'palisade' && action.kind === 'play') {
      assert.equal(action.server, 'new')
      assert.equal(v.servers.length, 3, 'There are only centrals before the first install')
      assert.ok(v.corp.hand.some(f => f.uid === action.card))
    }
    if (lesson === corpIntro && action.id === 'offworld_office' && action.kind === 'play') {
      const server = v.servers.find(s => s.id === action.server)!
      assert.equal(server.ice[0].id, 'palisade')
      assert.ok(!server.ice[0].rezzed && !server.root.length)
      assert.equal(v.corp.credits, 9, 'Install is free, rez comes later')
    }
    g.apply(v.side, action.key)
  }
  return g
}

test('The Corp builds the remote from hand, stops the opening run and scores behind ice', () => {
  const g = playLesson(corpIntro, 4)
  const v = g.project('corp')
  assert.equal(v.corp.goal, 7)
  assert.equal(v.runner.goal, 7)
  assert.equal(v.turn, 2)
  assert.equal(v.winner, 'corp')
  assert.equal(v.reason, 'Mission complete')
  assert.equal(v.corp.points, 2)
  assert.equal(v.corp.scored[0].id, 'offworld_office')
  assert.equal(v.corp.credits, 10, 'Offworld Office pays 7 even on the score that finishes this lesson')
  assert.equal(v.servers.find(s => s.id === 'remote1')!.ice[0].rezzed, true)
})

test('After the full Corp tutorial the player can afford the suggested score and play on', () => {
  const g = playLesson(corpGame)
  const v = g.project('corp')
  assert.equal(v.mission, undefined)
  assert.equal(v.turn, 3)
  assert.equal(v.decision, 'corp')
  assert.equal(v.corp.goal, 6)
  assert.equal(v.corp.credits, 3)
  assert.equal(v.corp.clicks, 3)
  assert.ok(!v.servers.find((s) => s.id === 'rd')!.ice[0].rezzed)
  for (const kind of ['advance', 'advance', 'advance', 'score']) {
    const a = g.project('corp').actions.find((a) => a.kind === kind && a.id === 'offworld_office')
    assert.ok(a)
    g.apply('corp', a.key)
  }
  const after = g.project('corp')
  assert.equal(after.corp.points, 2)
  assert.equal(after.corp.credits, 7)
  assert.ok(!after.winner)
})

test('Leaving the agenda unmarked keeps two extra credits but delays the score', () => {
  const g = playLesson(corpGame, undefined, true)
  const v = g.project('corp')
  const server = v.servers.find(s => s.id === 'remote1')!
  assert.ok(server.ice[0].rezzed)
  assert.equal(server.root[0].id, 'offworld_office')
  assert.equal(server.root[0].counters?.advancement ?? 0, 0)
  assert.equal(v.corp.credits, 5)
  for (let i = 0; i < 3; i++)
    g.apply('corp', g.project('corp').actions.find(a => a.kind === 'advance' && a.id === 'offworld_office')!.key)
  assert.equal(g.project('corp').corp.clicks, 0)
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'score'))
})
