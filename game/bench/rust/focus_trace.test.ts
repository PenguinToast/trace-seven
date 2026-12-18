import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { basics } from '../../engine/actions.ts'
import type { Action, View } from '../../types.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { fixture, put } from '../../tests/rulings/rigCases.ts'
import { focusPath, focusTrace } from './focus_trace.ts'
import { trace } from './oracle.ts'
import { schedule } from './policy_probe.ts'
import { observation } from './tensor.ts'

const option = (terms: Partial<Action>): Action => ({ kind: 'choice', label: 'ignored', key: 'ignored', ...terms })
const opponent = decks['starter-corp'].cards

function runnerView(): View {
  const g = fixture()
  put(g, 'spin_doctor', 'new')
  const v = decisionView(g, { side: 'runner', phase: 'action', options: basics(g, 'runner', []) })
  v.servers[3].root = [{ uid: 'duplicate', id: 'spin_doctor' }, { uid: 'accessed', seenId: 'spin_doctor' }]
  v.phase = 'access'
  v.accessing = { id: 'spin_doctor', from: 'remote1', index: 1 }
  v.focus = { uid: 'accessed', id: 'spin_doctor' }
  v.actions = [option({ access: 'leave' })]
  return v
}

test('The focused copy is independent of other identical prints and fallback excludes explicit references', () => {
  const v = runnerView()
  v.actions.push(option({ card: 'accessed' }), option({ card: 'duplicate' }),
    option({ accessUid: 'accessed' }), option({ card: 'no-longer-present', id: 'palisade' }))
  const compact = observation(v, opponent)
  const row = compact.board.findIndex(b => b[1] === 16 && b[3] === 2) + 1
  assert.deepEqual(focusPath(v, opponent), { seat: 'runner', zone: 16, path: 'remote1.root.1',
    site: 4, position: 2, id: 'spin_doctor', row, fallback: [0, 4] })
  v.servers[3].root.reverse()
  const moved = focusPath(v, opponent)
  assert.equal(moved.row, row - 1)
  assert.equal(moved.position, 1)
  assert.equal(moved.path, 'remote1.root.0')
})

test('Action labels follow the exact copy and take coordinates from the target before the source', () => {
  const v = runnerView()
  v.actions.push(option({ card: 'duplicate', target: 'accessed' }),
    option({ triggerSubject: 'duplicate', server: 'rd' }), option({ server: 'rd' }))
  const board = observation(v, opponent).board
  const slot = board.findIndex(b => b[1] === 16 && b[3] === 2) + 1
  const rd = board.findIndex(b => b[1] === 14 && b[2] === 2) + 1
  const print = board[slot - 1][0]
  assert.ok(print && rd)
  assert.deepEqual(focusPath(v, opponent, true).links, [
    [print, slot, 0, 4, 2], [print, slot - 1, slot, 4, 2],
    [print, slot, slot - 1, 4, 1], [print, slot, rd, 2, 0],
  ])
  v.focus = undefined
  assert.deepEqual(focusPath(v, opponent, true).links, [
    [0, 0, 0, 0, 0], [print, slot - 1, slot, 4, 2],
    [0, 0, slot - 1, 4, 1], [0, 0, rd, 2, 0],
  ])
})

test('Destination labels distinguish a restored server, an abstention and an existing address', () => {
  const v = runnerView()
  v.phase = 'action'
  v.focus = undefined
  v.accessing = undefined
  v.runner.hand = [{ uid: 'event', id: 'bravado' }]
  v.actions = [
    option({ kind: 'play', card: 'event', runTargets: ['hq'] }),
    option({ runTargets: ['rd'] }),
    option({ kind: 'play', card: 'event', server: 'hq', runTargets: ['rd'] }),
  ]
  assert.throws(() => focusPath(v, opponent, false, true), /requires --links/)
  const { destinations, ...ordinary } = focusPath(v, opponent, true, true)
  assert.deepEqual(ordinary, focusPath(v, opponent, true))
  assert.deepEqual(destinations, [[0, 'soleRun', true], [1, 'soleRun', false]])
})

test('No inferred card from a hidden hand, an access placeholder, or another visible copy of an R&D focus', () => {
  const v = runnerView()
  v.corp.hand = [{ uid: 'hidden-0' }, { uid: 'seen', id: 'spin_doctor' }]
  v.accessing = { ...v.accessing!, from: 'rd' }
  v.focus = { ...v.focus!, uid: 'unprojected-deck-slot' }
  const first = focusPath(v, opponent)
  const prefix = observation(v, opponent).board.filter(b => b[1] <= 17).length
  assert.deepEqual(first, { seat: 'runner', zone: 18, path: 'focus', row: prefix + 1,
    site: 0, position: 0, id: 'spin_doctor', fallback: [0] })
  assert.deepEqual(focusPath(v, opponent, true).links?.[0].slice(1), [prefix + 1, 0, 0, 0])
  v.focus.uid = 'different-handle'
  assert.deepEqual(focusPath(v, opponent), first)
  v.focus = undefined
  assert.deepEqual(focusPath(v, opponent), { seat: 'runner', zone: 0, path: null, row: 0,
    site: 0, position: 0, id: null, fallback: [] })
  assert.throws(() => focusPath({ ...v, decision: 'corp' }, opponent), /acting seat/)
  assert.throws(() => focusPath({ ...v, corp: { ...v.corp, deckOrder: ['spin_doctor'] } }, opponent), /acting seat/)
})

test('Only an off-board focus adds a current face, independent of the synthetic access', () => {
  const v = runnerView()
  assert.throws(() => focusPath(v, opponent, false, false, true), /requires --links/)
  assert.deepEqual(focusPath(v, opponent, true, false, true).current, [])
  v.focus = { uid: 'revealed', id: 'palisade' }
  const { current, ...original } = focusPath(v, opponent, true, false, true)
  assert.deepEqual(original, focusPath(v, opponent, true))
  assert.equal(current?.length, 32)
  assert.deepEqual([1, 4, 15, 23].map(i => current![i]), [18, 1, 1, 1])
  assert.notEqual(current![0], observation(v, opponent).board.find(b => b[1] === 18)![0])
  v.focus = undefined
  assert.deepEqual(focusPath(v, opponent, true, false, true).current, [])
})

test('Projected summaries, hosted children and resolving duplicates retain physical pile order', () => {
  const v = runnerView()
  v.accessing = undefined
  v.runner.other = [{ uid: 'removed', id: 'overclock' }, { uid: 'playing', id: 'overclock' }]
  v.focus = v.runner.other[1]
  assert.equal(focusPath(v, opponent).path, 'runner.other.1')
  v.servers[0].ice = [{ uid: 'host', hosted: [{ uid: 'tool', id: 'botulus', hostedState: 'installed' }] }]
  v.focus = v.servers[0].ice[0].hosted![0]
  const hosted = focusPath(v, opponent)
  assert.equal(hosted.path, 'hq.ice.0.hosted.0')
  assert.deepEqual([hosted.zone, hosted.site, hosted.position, hosted.id], [17, 1, 1, 'botulus'])
  v.focus = v.servers[0].ice[0]
  assert.equal(focusPath(v, opponent).id, null)
  v.focus = v.runner.identity
  assert.equal(focusPath(v, opponent).path, 'runner.identity')
})

test('A skipped-pass transcript expands exactly once per step and inline focus matches the public sidecar', () => {
  const work = { ...schedule('focus-trace', 1), forced_passes: true }
  const choices: number[][] = [[], []]
  const deal = 1
  let steps = 0
  for (const row of trace(work.pairs[deal], { seed: work.seed, index: deal, mode: 'economy', limit: 6000 })) {
    if (row.type !== 'step') continue
    steps++
    if (!row.step || row.actions.length !== 1 || row.actions[0].kind !== 'continue') choices[deal].push(row.choice)
  }
  const sidecar = [...focusTrace(work, choices, deal, 1)]
  assert.equal(sidecar.length, steps)
  assert.ok(steps > choices[deal].length)
  const labelled = [...focusTrace(work, choices, deal, 1, false, true)]
  const inline = focusTrace(work, choices, deal, 1, true, true)
  assert.equal(labelled.length, steps)
  for (const row of focusTrace(work, choices, deal, 1, true)) {
    assert.ok('type' in row)
    const enriched = inline.next().value
    assert.ok(enriched && 'type' in enriched)
    if (row.type === 'game') assert.equal(row.tensorProfile, 'manual-compact-8')
    if (row.type !== 'step') {
      assert.deepEqual(enriched, row)
      continue
    }
    assert.equal(enriched.type, 'step')
    assert.deepEqual(enriched.focusTrace, labelled[row.step])
    assert.equal(enriched.focusTrace.links?.length, row.actions.length)
    // The verifier labels must never change chosen actions, hidden-state
    // reference fields, compact inputs or the subsequent previous action.
    const { links, ...original } = enriched.focusTrace
    assert.deepEqual({ ...enriched, focusTrace: original }, row)
    assert.deepEqual(row.focusTrace, sidecar[row.step])
    assert.deepEqual([row.focusTrace.seed, row.focusTrace.deal, row.focusTrace.step, row.focusTrace.seat],
      [work.seed + '/1', 1, row.step, row.side])
    assert.deepEqual(Object.keys(row.focusTrace).sort(),
      ['deal', 'fallback', 'id', 'path', 'position', 'row', 'seat', 'seed', 'site', 'step', 'zone'])
  }
  assert.ok(inline.next().done)
  choices[deal].push(0)
  assert.throws(() => [...focusTrace(work, choices, deal, 1)], /trailing choices/)
})
