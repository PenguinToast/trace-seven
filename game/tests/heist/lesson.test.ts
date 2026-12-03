import assert from 'node:assert/strict'
import test from 'node:test'
import { toHeadquarters } from './finish.ts'
import { missingBreaker, nextLesson } from '../../heist/lesson.ts'
import { planHeist, type Heist } from '../../heist/model.ts'

const finale: Heist = {
  ...toHeadquarters(planHeist('docklands_pass', 1, 1)),
  gear: ['makler', 'sang_kancil'],
}
const reveal = { plan: 'damage', ice: 'sentry' } as const

test('Gear cues use earned reports only, with a factual debrief after a lost finale', () => {
  assert.equal(missingBreaker(finale), undefined)
  const learned = { ...finale, dossier: reveal }
  assert.equal(missingBreaker(learned)?.id, 'carmen')
  assert.equal(missingBreaker({ ...learned, gear: ['carmen', 'makler'] }), undefined)
  assert.equal(missingBreaker({ ...learned, gear: ['makler'] }), undefined)
  assert.equal(missingBreaker({ ...learned, runner: 'shaper', gear: ['pressure_spike', 'unity'] })?.id, 'orca')
  const end = { heist: finale, reason: 'Flatline', heistReveal: reveal }
  assert.equal(nextLesson(end), undefined)
  assert.equal(nextLesson({ ...end, winner: 'runner' }), undefined)
  const advice = nextLesson({ ...end, winner: 'corp' })!
  assert.match(advice.text, /R&D/)
  assert.match(advice.text, /no permanent breaker/)
  assert.doesNotMatch(advice.text, /Carmen|try /i)
  const corrected = nextLesson({ ...end, winner: 'corp', heist: { ...learned, gear: ['carmen', 'makler'] } })!
  assert.match(corrected.text, /Six of nine agendas/)
  assert.doesNotMatch(corrected.text, /Protect|try /i)
})

test('A debrief can flag a remaining Corp power only if it actually survived the raids', () => {
  const h: Heist = { ...finale, dossier: reveal, gear: ['makler', 'carmen'] }
  const end = { heist: h, winner: 'corp', reason: 'Agenda points', heistReveal: reveal,
    score: { runner: 3, corp: 7, turn: 10 } } as const
  assert.match(nextLesson(end)!.title, /Index/)
  const offline = { ...h, sites: h.sites!.map(s => ({ ...s, result: 'off' as const })) }
  assert.equal(nextLesson({ ...end, heist: offline }), undefined)
  assert.equal(nextLesson({ ...end, reason: 'Concession' }), undefined)
  assert.equal(nextLesson({ ...end, winCondition: 'concession', reason: 'Withdrew from the job' }), undefined)
  assert.deepEqual(nextLesson({ ...end, winCondition: 'points', reason: 'Concession' }), nextLesson(end))
  const death = nextLesson({ ...end, heist: planHeist('docklands_pass', 1, 1), reason: 'Flatline' })!
  assert.doesNotMatch(death.title + death.text, /Retaliation|Index|sentr/i)
})
