import assert from 'node:assert/strict'
import test from 'node:test'
import { emptyCollection, planHeist, signatures, supplyFor, type Collection } from '../../heist/model.ts'
import { loanPreset, validSideboard } from '../../heist/kits.ts'
import { restoreHeistPlan, type HeistPlan } from '../../ui/heistPlan.ts'

const c: Collection = { ...emptyCollection, unlocked: signatures, attempts: 8, citySeed: 25,
  clears: { swift: 3 }, favors: { courier: 1, fence: 1 }, crews: { courier: ['loup', 'criminal'] } }
const h = { ...planHeist('swift', 2, c, 'lab', 'fence'), ...supplyFor(c), runner: 'loup', lender: 'courier' } as const
const sideboard = loanPreset(h)!.cards
const saved: HeistPlan = { runner: h.runner, signature: h.signature, security: h.security, sideboard,
  attempt: h.attempt, citySeed: c.citySeed, invitation: 'fence', destination: 'lab', sponsor: h.lender, lender: h.lender }

test('Returning to a route preserves the opening hand, contract and independent outpost lender', () => {
  const reopened = restoreHeistPlan(c, saved)
  assert.equal(reopened.runner, 'loup')
  assert.equal(reopened.signature, 'swift')
  assert.equal(reopened.security, 2)
  assert.equal(reopened.invitation, 'fence')
  assert.equal(reopened.sponsor, 'courier')
  assert.equal(reopened.destination, 'lab')
  assert.deepEqual(reopened.sideboard, sideboard)
  const invited = restoreHeistPlan(c, saved, { invitation: 'technician' })
  assert.equal(invited.invitation, 'technician')
  assert.equal(invited.sponsor, 'courier')
  assert.deepEqual(invited.sideboard, sideboard)
  const borrowed = restoreHeistPlan(c, saved, { sponsor: 'courier' })
  assert.equal(borrowed.invitation, undefined)
  assert.deepEqual(borrowed.sideboard, sideboard)
})

test('A new deal or an incompatible Safehouse invite replaces only lost loans and requires review', () => {
  const next = restoreHeistPlan({ ...c, attempts: c.attempts + 1 }, saved)
  assert.equal(next.invitation, undefined)
  assert.equal(next.destination, undefined)
  assert.equal(next.sponsor, undefined)
  assert.equal(next.signature, saved.signature)
  assert.equal(next.security, saved.security)
  const invite = restoreHeistPlan(c, { ...saved, invitation: 'courier', sponsor: undefined },
    { invitation: 'technician', destination: 'lab' })
  assert.equal(invite.invitation, 'technician')
  for (const plan of [next, invite]) {
    assert.deepEqual(plan.replaced, sideboard)
    assert.ok(validSideboard(plan.sideboard, { ...h, lender: undefined }))
    assert.deepEqual(plan.sideboard.map((id, i) => id !== sideboard[i]), sideboard.map(id => id === 'virtuoso'))
  }
})

test('Explicit starters take precedence and remembered choices cannot grant locked unlocks', () => {
  const chosen = restoreHeistPlan(c, saved, { runner: 'shaper', signature: 'chisel' })
  assert.equal(chosen.runner, 'shaper')
  assert.equal(chosen.signature, 'chisel')
  assert.equal(chosen.invitation, 'fence')
  const locked = restoreHeistPlan(emptyCollection, saved)
  assert.equal(locked.runner, undefined)
  assert.equal(locked.signature, emptyCollection.unlocked[0])
  assert.equal(locked.security, undefined)
  assert.equal(locked.sideboard, undefined)
  assert.equal(locked.sponsor, undefined)
  assert.equal(locked.invitation, undefined)
})
