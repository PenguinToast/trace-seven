import test from 'node:test'
import assert from 'node:assert/strict'
import { library } from '../../lists.ts'
import { Match } from '../../engine.ts'
import { getChapter } from '../../story/index.ts'
import { corpIntro, corpGame } from '../../story/lessonCorp.ts'
import type { Lesson } from '../../story/lessons.ts'

function playLesson(lesson: Lesson, chapter?: number) {
  const c = chapter ? getChapter(chapter) : undefined
  const g = new Match(
    lesson.seed,
    library[c?.deck ?? 'starter-corp'],
    library[c?.enemyDeck ?? 'starter-runner'],
    c?.mission,
  )
  for (const [i, step] of lesson.steps.entries()) {
    const v = g.project(g.project('corp').decision)
    const action = step.pick(v)
    assert.ok(action, lesson.seed + ' step ' + (i + 1) + ' · ' + v.phase)
    assert.equal(!!(step.title && step.text), v.side === 'corp')
    g.apply(v.side, action.key)
  }
  return g
}

test('Guided Corp mission stops both opening runs and wins with a score behind ice', () => {
  const g = playLesson(corpIntro, 4)
  const v = g.project('corp')
  assert.equal(v.corp.goal, 7)
  assert.equal(v.runner.goal, 7)
  assert.equal(v.turn, 2)
  assert.equal(v.winner, 'corp')
  assert.equal(v.reason, 'Mission complete')
  assert.equal(v.corp.points, 2)
  assert.equal(v.corp.scored[0].id, 'offworld_office')
  assert.equal(v.corp.credits, 8, 'Offworld Office pays 7 even on the score that finishes this lesson')
  for (const server of ['hq', 'remote1'])
    assert.equal(v.servers.find((s) => s.id === server)!.ice[0].rezzed, true)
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
