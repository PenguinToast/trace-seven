import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { basics } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { fixture, put } from '../../tests/rulings/rigCases.ts'
import type { Action, View } from '../../types.ts'
import { inspectLinks, linkedObservation } from './link_probe.ts'
import { RunHistory, auditObservation, auditPacker, policyMagic, policyObservation, words } from './tensor.ts'

const opponent = decks['starter-corp'].cards
const option = (terms: Partial<Action>): Action => ({ key: 'ignored', label: 'Ignored', kind: 'choice', ...terms })

function position(): View {
  const g = fixture()
  put(g, 'spin_doctor', 'new')
  const v = decisionView(g, { phase: 'action', side: 'runner', options: basics(g, 'runner', []) })
  v.servers[3].root = [{ uid: 'a', id: 'spin_doctor' }, { uid: 'b', seenId: 'spin_doctor' }]
  v.rig = [{ uid: 'host', id: 'muse', hosted: [{ uid: 'child', id: 'cleaver', hostedState: 'installed' }] }]
  return v
}

test('Physical focus and access tools address the right copies without importing captions, prices or facts', () => {
  const v = position()
  v.phase = 'access'
  v.focus = { uid: 'b', id: 'spin_doctor' }
  v.accessing = { id: 'spin_doctor', from: 'remote1', index: 1 }
  v.actions = [
    option({ access: 'leave' }),
    option({ access: 'ability', accessUid: 'child', accessSource: 'cleaver' }),
    option({ access: 'trash', accessUid: 'child', card: 'a', creditCost: 2 }),
  ]
  const { row, links, focus, base } = inspectLinks(v, opponent)
  assert.equal(focus?.path, 'remote1.root.1')
  assert.equal(focus?.duplicate, true)
  assert.deepEqual(links.map(l => l.source.face?.path), ['remote1.root.1', 'rig.0.hosted.0', 'remote1.root.0'])
  assert.deepEqual(row.board.filter(b => b[1] === 16).map(b => b[15]), [0, 1])
  assert.ok(base.board.some(b => b[1] === 18))
  assert.ok(!row.board.some(b => b[1] === 18))
  assert.deepEqual(row.actions[0].slice(24, 26), [4, 2])
  assert.equal(row.actions[1][0], row.board[row.actions[1][2] - 1][0])
  assert.deepEqual(row.state, base.state)
  for (const [i, a] of row.actions.entries()) {
    const untouched = base.actions[i].slice()
    for (const k of [0, 2, 3, 24, 25]) untouched[k] = a[k]
    assert.deepEqual(a, untouched)
  }
  const packed = words(linkedObservation(v, opponent))
  assert.deepEqual(packed, words(row))
  assert.equal(packed[2], -1)
  assert.equal(packed[3], 0)
  assert.ok(packed.slice(-row.board.length).every(label => label === -1))
  v.actions = v.actions.map(a => ({ ...a, key: 'different', label: 'Changed caption' }))
  v.prompt = 'Other wording'
  assert.deepEqual(words(linkedObservation(v, opponent)), packed)
})

test('A detached R&D focus cannot bind to HQ or an installed duplicate, or survive a focusless prompt', () => {
  const v = position()
  v.phase = 'access'
  v.corp.hand = [{ uid: 'hidden-0' }, { uid: 'hq', id: 'spin_doctor' }]
  v.focus = { uid: 'deck', id: 'spin_doctor' }
  v.accessing = { id: 'spin_doctor', from: 'rd', index: 1 }
  v.actions = [option({ access: 'leave' })]
  const { row, focus } = inspectLinks(v, opponent)
  assert.equal(focus?.path, 'focus')
  assert.equal(focus?.duplicate, true)
  assert.equal(row.board[row.actions[0][2] - 1][1], 18)
  v.focus = undefined
  const next = linkedObservation(v, opponent, row.actions[0])
  assert.equal(next.actions[0][2], 0)
  assert.equal(next.actions[0][0], 0)
  assert.equal(next.board.find(b => b[1] === 22)?.[0], row.actions[0][0])
  assert.ok(!next.board.some(b => b[1] === 18))
})

test('Explicit targets precede subjects, servers, ICE quotes and sole affordable run destinations', () => {
  const v = position()
  v.servers[0].ice = [{ uid: 'ice', id: 'palisade' }]
  v.runner.discard = [{ uid: 'one', id: 'sure_gamble' }, { uid: 'two', id: 'sure_gamble' }]
  const quote = { ice: 'ice', eligible: [0], max: 1, boost: 2, price: 1, per: 1 }
  v.actions = [
    option({ target: 'b', triggerSubject: 'two', server: 'rd' }),
    option({ pickPurpose: 'order', triggerSubject: 'two', server: 'rd' }),
    option({ triggerSubject: 'a', breakQuote: quote }),
    option({ server: 'rd', breakQuote: quote }),
    option({ breakQuote: quote, runTargets: ['rd'] }),
    option({ kind: 'play', runTargets: ['rd'] }),
    option({ kind: 'play', runTargets: ['hq', 'rd'] }),
    option({ kind: 'play', runTargets: [] }),
  ]
  const { row, links } = inspectLinks(v, opponent)
  assert.deepEqual(links.map(l => l.target.role),
    ['target', 'subject', 'subject', 'server', 'quotedIce', 'soleRun', 'none', 'none'])
  assert.deepEqual(links.map(l => l.target.face?.path),
    ['remote1.root.1', 'runner.discard.1', 'remote1.root.0', 'rd', 'hq.ice.0', 'rd', undefined, undefined])
  assert.deepEqual(row.actions.map(a => a.slice(24, 26)),
    [[4, 2], [0, 0], [4, 1], [2, 0], [1, 1], [2, 0], [0, 0], [0, 0]])
  assert.equal(row.actions[5][4], 0)
  assert.equal(row.actions[4][34], 0)
})

test('A displayed ICE handle can still name its exact Archives copy after leaving play', () => {
  const v = position()
  v.run = { server: 'hq', phase: 'movement', position: 1, ice: 'gone' }
  v.corp.discard = [{ uid: 'other', id: 'palisade' }, { uid: 'gone', id: 'palisade' }]
  v.actions = [option({ kind: 'dynamic-ability', dynamic: 'pump', card: 'child' })]
  const { row, links, base } = inspectLinks(v, opponent)
  assert.equal(base.actions[0][3], 0)
  assert.equal(links[0].target.face?.path, 'corp.discard.1')
  assert.equal(row.board[row.actions[0][3] - 1][1], 7)
  v.run.ice = 'not-visible'
  assert.equal(linkedObservation(v, opponent).actions[0][3], 0)
})

test('Seat history preserves the actual linked choice coordinates across board changes without reusing pointers', () => {
  const v = position(), history = new RunHistory()
  v.focus = v.servers[3].root[1]
  v.actions = [option({ server: 'hq' }), option({ server: 'rd' })]
  const first = linkedObservation(v, opponent, undefined, history)
  v.servers.pop()
  v.focus = undefined
  v.actions = [option({ kind: 'credit' })]
  const next = linkedObservation(v, opponent, first.actions[1], history)
  const previous = next.board.find(b => b[1] === 22)!
  assert.equal(previous[0], first.actions[1][0])
  assert.deepEqual(previous.slice(4, 6), [2, 0])
  assert.deepEqual(previous.slice(20, 22), [0, 0])
  assert.deepEqual(next.actions[0].slice(2, 4), [0, 0])
})

test('Compact 9 links only the current menu and advances the compact 8 observation history once', () => {
  const profile = { live_ice: true, subroutines: true, captions: true, run_history: true,
    access_links: true, current_links: true }
  const v = position()
  class CountHistory extends RunHistory {
    count = 0
    override observe(...args: Parameters<RunHistory['observe']>) {
      this.count++
      super.observe(...args)
    }
  }
  const history = new CountHistory()
  v.focus = v.servers[3].root[1]
  v.actions = [option({}), option({ target: 'a' })]
  const { row, base } = inspectLinks(v, opponent)
  const first = policyObservation(v, opponent, undefined, profile, history)
  assert.equal(history.count, 1)
  assert.deepEqual(words(first), words(row))
  assert.deepEqual(first.historyActions, base.actions)
  assert.notEqual(first.actions[1][0], base.actions[1][0])
  assert.deepEqual(first.actions[1].slice(24, 26), [4, 1])
  v.focus = undefined
  v.servers.pop()
  v.actions = [option({ kind: 'credit' })]
  const next = policyObservation(v, opponent, first.historyActions![1], profile, history)
  assert.equal(history.count, 2)
  const carry = next.board.find(b => b[1] === 22)!
  assert.equal(carry[0], base.actions[1][0])
  assert.deepEqual(carry.slice(4, 6), [0, 0])
  assert.throws(() => policyObservation(v, opponent, undefined, profile), /require compact 8/)
  assert.throws(() => policyMagic({ ...profile, access_links: false }), /Invalid observation profile/)
})

test('Compact 9 audit preserves focus transitions, original choice history and physical address checks', () => {
  const profile = { live_ice: true, subroutines: true, captions: true, run_history: true,
    access_links: true, current_links: true }
  const v = position()
  const audit = new RunHistory(), reference = new RunHistory()
  let previous: number[] | undefined
  function compare() {
    const expected = policyObservation(v, opponent, previous, profile, reference)
    const actual = auditObservation(v, opponent, previous, profile, audit)
    assert.deepEqual(actual, expected)
    previous = actual.historyActions![0]
    return actual
  }
  v.focus = undefined
  v.actions = [option({ card: 'child', target: 'b' })]
  const first = compare()
  assert.ok(first.actions[0][3] > 0)
  assert.equal(previous![3], 0)
  v.phase = 'access'
  v.accessing = { id: 'spin_doctor', from: 'rd', index: 1 }
  v.focus = { uid: 'revealed', id: 'spin_doctor' }
  v.actions = [option({ access: 'leave' })]
  assert.equal(compare().board.filter(b => b[1] === 18).length, 1)
  v.focus = undefined
  assert.equal(compare().actions[0][2], 0)
  assert.ok(previous![2] > 0)
  // Nothing cached from the earlier menu may legitimize a duplicate handle.
  v.rig.push({ uid: 'child', id: 'cleaver' })
  assert.throws(() => auditObservation(v, opponent, previous, profile, audit), /Duplicate projected handle/)
})

test('Cached registrations leave live host, subroutine, access and history links byte-exact', () => {
  const profile = { live_ice: true, subroutines: true, captions: true, run_history: true,
    access_links: true, current_links: true }
  const v = position(), reference = new RunHistory()
  const pack = auditPacker(opponent, profile, new RunHistory())
  let previous: number[] | undefined
  function compare() {
    const expected = policyObservation(v, opponent, previous, profile, reference)
    const { packed, selected } = pack(v, previous, 0)
    assert.deepEqual(packed, words(expected))
    assert.deepEqual(selected, expected.historyActions![0])
    previous = selected
  }
  assert.ok(v.decklist && Object.isFrozen(v.decklist))
  v.actions = [option({ kind: 'credit' })]
  compare()
  v.servers[0].ice = [{ uid: 'ice', id: 'palisade', rezzed: true,
    subs: [{ label: 'End the run', broken: false, fired: false }] }]
  v.actions = [option({ card: 'child', server: 'rd' }), option({ target: 'b' })]
  compare()
  v.phase = 'access'
  v.focus = { uid: 'detached', id: 'spin_doctor' }
  v.accessing = { id: 'spin_doctor', from: 'rd', index: 1 }
  v.actions = [option({ access: 'leave' })]
  compare()
  // The same number of rows does not make a different registration reusable.
  v.decklist = Object.freeze({ ...v.decklist, sure_gamble: (v.decklist.sure_gamble ?? 0) + 1 })
  compare()
  v.rig.push({ uid: 'child', id: 'cleaver' })
  assert.throws(() => pack(v, previous, 0), /Duplicate projected handle/)
})
