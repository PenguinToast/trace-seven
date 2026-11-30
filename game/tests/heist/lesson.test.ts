import assert from 'node:assert/strict'
import test from 'node:test'
import { missingBreaker, nextLesson } from '../../heist/lesson.ts'
import { nextHeist, planHeist, type Heist } from '../../heist/model.ts'

const finale: Heist = {
  ...nextHeist(nextHeist(planHeist('docklands_pass', 1, 1))),
  gear: ['makler', 'sang_kancil'],
}
const reveal = { plan: 'damage', ice: 'sentry' } as const

test('Gear cues use earned reports only, with retrospective advice after a lost finale', () => {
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
  assert.match(advice.text, /Carmen/)
  const corrected = nextLesson({ ...end, winner: 'corp', heist: { ...learned, gear: ['carmen', 'makler'] } })!
  assert.match(corrected.text, /Protect/)
})

test('A debrief can flag a remaining Corp power only if it actually survived the raids', () => {
  const h: Heist = { ...finale, dossier: reveal, gear: ['makler', 'carmen'] }
  const end = { heist: h, winner: 'corp', reason: 'Agenda points', heistReveal: reveal,
    score: { runner: 3, corp: 7, turn: 10 } } as const
  assert.match(nextLesson(end)!.title, /Index/)
  const offline = { ...h, sites: h.sites!.map(s => ({ ...s, result: 'off' as const })) }
  assert.doesNotMatch(nextLesson({ ...end, heist: offline })!.title, /Index/)
  assert.equal(nextLesson({ ...end, reason: 'Concession' }), undefined)
  const death = nextLesson({ ...end, heist: planHeist('docklands_pass', 1, 1), reason: 'Flatline' })!
  assert.doesNotMatch(death.title + death.text, /Retaliation|Index|sentr/i)
})
