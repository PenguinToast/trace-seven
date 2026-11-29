import assert from 'node:assert/strict'
import test from 'node:test'
import { campaignId, rival, type Brief } from '../../protocol.ts'
import { course, courseProgress, nextLesson, pendingLesson } from '../../story/course.ts'

function attempt(lesson: NonNullable<Brief['lesson']>, changes: Partial<Brief> = {}): Brief {
  const { side, chapter, name } = course.find(e => e.key === lesson)!
  return {
    runId: 'lessons', campaign: campaignId, chapter, lesson, side, winner: side,
    title: name, id: lesson, at: 0, revision: 1, branch: 0,
    share: false, shared: false, rematch: false, ...changes,
  }
}

test('A seat switch resumes the right save and skips exercises already won in the separate tracks', () => {
  const first = attempt('firstRun')
  const priorDeal = attempt('runnerIntro', { olderLessonDeal: true })
  assert.equal(pendingLesson([{ ...priorDeal, winner: undefined }], 'runnerIntro'), undefined)
  assert.equal(nextLesson(first, [])?.key, 'corpIntro')
  assert.equal(nextLesson(attempt('corpIntro'), [])?.key, 'runnerIntro')
  const saves = [
    first, priorDeal, attempt('runnerTerms'), attempt('corpIntro', { winner: undefined }),
    attempt('corpIntro', { runId: 'story' }), attempt('corpFlatline', { campaign: undefined }),
  ]
  const next = nextLesson(first, saves)!
  assert.equal(next.side, 'corp')
  assert.equal(pendingLesson(saves, next.key)?.id, 'corpIntro')
  assert.equal(nextLesson(attempt('corpIntro'), saves)?.key, 'runnerBreakers')
  assert.equal(nextLesson(attempt('runnerBreakers'), saves)?.key, 'corpFlatline')
  assert.equal(nextLesson(attempt('corpFlatline'), saves)?.key, 'runnerTrace')
  assert.equal(courseProgress(saves).size, 3)
})

test('Both starter games count on a normal loss. A concession or a failed objective still needs a retry', () => {
  const exercises = course.filter(e => e.setup !== 'starter').map(e => attempt(e.key))
  const games = course.filter(e => e.setup === 'starter').map(e =>
    attempt(e.key, { winner: rival(e.side), reason: 'Agenda points' }))
  assert.equal(nextLesson(games[0], exercises)?.key, 'runnerGame')
  assert.equal(nextLesson(games[1], [...exercises, ...games]), undefined)
  assert.equal(nextLesson(games[1], [...exercises.slice(1), ...games])?.key, 'firstRun')
  assert.equal(courseProgress([
    { ...games[0], reason: 'Concession' }, attempt('runnerTerms', { winner: 'corp', reason: 'Agenda points' }),
    attempt('runnerBreakers', { winner: 'corp', reason: 'Flatline' }),
  ]).size, 0)
})

test('A standalone exercise resumes independently of both older Runner saves and the shared mission', () => {
  const saves = [
    attempt('runnerIntro', { lesson: undefined, winner: undefined, mission: 'receipt' }),
    attempt('runnerGame', { lesson: undefined, winner: undefined }),
    attempt('runnerBreakers', { winner: undefined, mission: 'receipt' }),
  ]
  for (const key of ['runnerIntro', 'runnerGame', 'runnerBreakers'] as const)
    assert.equal(pendingLesson(saves, key)?.id, key)
  const previous = course.filter(e => e.chapter || e.setup === 'starter').map(e => attempt(e.key, { lesson: undefined }))
  assert.equal(nextLesson(attempt('runnerGame'), previous)?.key, 'firstRun')
  previous.push(attempt('firstRun'))
  assert.equal(nextLesson(attempt('runnerGame'), previous)?.key, 'runnerBreakers')
  assert.equal(nextLesson(attempt('runnerBreakers'), previous), undefined)
})
