import assert from 'node:assert/strict'
import test from 'node:test'
import type { BoardEvent, View } from '../../types.ts'
import { accessLoss, accessWindow, consecutive, runnerAccess, staysAtSource } from '../../ui/table/accessHistory.ts'
import { asideAccess } from '../../ui/table/asideAccess.ts'

const focus = { id: 'pad_campaign', uid: 'seen-0' }
function hand(index: number) {
  const accessing = { from: 'hq', id: focus.id, index }
  return {
    side: 'runner', phase: 'access', focus, accessing,
    priorAccess: index > 1 ? { id: focus.id, index: index - 1 } : undefined,
    servers: [], corp: { hand: [focus, { uid: 'hidden' }], other: [], deck: 10 },
    eventCount: index, events: [{ kind: 'run', side: 'runner', at: index, access: accessing }],
  } as unknown as View
}

test('Identical native HQ accesses have distinct receipts, even when the hand reuses the focus handle', () => {
  const before = hand(1), raw = hand(2)
  const view = accessWindow(before, raw)
  const first = runnerAccess(before)!, second = runnerAccess(view)!
  assert.notEqual(first.ref, second.ref)
  assert(consecutive(first, second, view, raw.events!))
  assert.equal(raw.events!.length, 1)
  assert.equal(view.events!.length, 2)
  assert.equal(accessWindow(view, raw).events!.length, 2)
  const trash = { kind: 'trash', zone: 'hand', from: 'hq', id: focus.id, side: 'corp', at: 3 } as const
  assert.equal(accessLoss(second, view, [trash]), trash)
  assert.equal(accessLoss(first, before, [...raw.events!, trash]), undefined)
  const fewer = { ...raw, corp: { ...raw.corp, hand: [{ uid: 'anonymous' }] } }
  assert(staysAtSource(first, view, fewer, [trash], second))
  assert(!staysAtSource(first, view, fewer, [trash]))
  assert(!staysAtSource(first, view, view, [{ kind: 'shuffle', side: 'corp', at: 3 }]))
})

test('A gap, rewind, new breach or different seat cannot inherit an earlier private access', () => {
  const before = hand(2)
  for (const next of [hand(4), hand(1), { ...hand(1), eventCount: 3 }, { ...hand(3), side: 'corp' as const }])
    assert.equal(accessWindow(before, next), next)
  assert.equal(runnerAccess({ ...before, side: 'corp' }), undefined)
  assert.equal(runnerAccess({ ...before, focus: undefined }), undefined)
  assert.equal(runnerAccess({ ...before, corp: { ...before.corp, hand: [{ uid: 'hidden' }] } }), undefined)
})

test('A short live receipt retains the public set-aside cause. A trash without a handle requires the exact copy in Archives', () => {
  const cause = { kind: 'card', id: 'deep_dive', playEvent: 1 } as const
  const card = { uid: 'public', id: focus.id, otherZone: 'aside' as const }
  const offer = { ...hand(2), corp: { ...hand(2).corp, other: [card], discard: [] },
    events: [{ kind: 'aside', from: 'deck', side: 'corp', at: 2, ids: [card.id], cause }] as BoardEvent[] }
  const accessing = { index: 1, from: 'rd', id: card.id }
  const v = accessWindow(offer, { ...offer, accessing, focus: card, eventCount: 3,
    events: [{ kind: 'run', side: 'runner', access: accessing, at: 3, cause }] })
  assert.equal(asideAccess(v)?.id, 'deep_dive')
  const a = runnerAccess(v)!
  const trash = { kind: 'trash', zone: 'other', from: 'rd', id: card.id, side: 'corp', at: 4 } as const
  const after = (uid: string) => ({ ...v, corp: { ...v.corp, other: [], discard: [{ ...card, uid }] } })
  assert.equal(accessLoss(a, v, [trash], after('duplicate')), undefined)
  assert.equal(accessLoss(a, v, [trash], after(card.uid)), trash)
})

test('Breach follows the exact installed child in a root, including on R&D, until its host leaves', () => {
  for (const [from, parent, id] of [['remote1', 'worlds_plaza', 'pad_campaign'], ['rd', 'awakening_center', 'eli_1_0']]) {
    const focus = { uid: 'child', id }
    const accessing = { from, id, index: 1 }
    const host = { uid: 'host', id: parent, hosted: [{ uid: focus.uid, hostedState: 'installed' as const }] }
    const server = { id: from, label: from, root: [host], ice: [] }
    const view: View = { ...hand(1), focus, accessing, servers: [server],
      events: [{ kind: 'run', side: 'runner', at: 1, access: accessing }] }
    const access = runnerAccess(view)
    assert(access)
    assert.equal(access.zone, 'installed')
    assert(staysAtSource(access, view, view, []))
    const other = { ...host, hosted: [{ ...focus, uid: 'other', hostedState: 'installed' as const }] }
    const changed = { ...view, servers: [{ ...server, root: [other] }] }
    assert(!staysAtSource(access, view, changed, []))
    assert.equal(runnerAccess(changed)?.zone, from === 'rd' ? 'deck' : undefined)
    const held = { ...host, hosted: [{ uid: focus.uid, hostedState: 'held' as const }] }
    assert(!staysAtSource(access, view, { ...view, servers: [{ ...server, root: [held] }] }, []))
  }
})
