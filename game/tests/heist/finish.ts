import assert from 'node:assert/strict'
import type { Contact } from '../../heist/contacts.ts'
import { nextHeist, planHeist, type Heist, type Prep, type Security } from '../../heist/model.ts'

// Follow a Safehouse lead along its bank without carrying loot or hardware into the test.
export function atRaid(signature: string, security: Security, attempt: number, job: Prep, contact?: Contact, loan = false) {
  let h = planHeist(signature, security, attempt, job, contact, loan)
  while (h.job !== job && h.job !== 'hq') h = nextHeist(h, undefined, undefined, job)
  assert.equal(h.job, job)
  return h
}

// When a test only needs Headquarters, mark all remaining jobs as misses.
// Use real transitions so both layouts have the correct stage and systems.
export function toHeadquarters(start: Heist) {
  let h = start
  while (h.job !== 'hq') h = nextHeist(h)
  return h
}
