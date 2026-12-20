import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { basics } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { add, fixture as rules, install, live, start, step } from '../../tests/rulings/corpRulingsHelpers.ts'
import { fixture, put } from '../../tests/rulings/rigCases.ts'
import type { BoardEvent, View } from '../../types.ts'
import { encode } from '../neural/encode2.ts'
import { RunHistory, auditObservation, observation, policyObservation, words } from './tensor.ts'

test('Moving a skip shortcut preserves the ordinary choice code and remembered actions', () => {
  const archives = rules()
  start(archives)
  for (const kind of ['credit', 'credit', 'credit', 'end-turn']) step(archives, kind)
  step(archives, 'select', archives.corp.hand.find(p => p.id === 'offworld_office'))
  install(archives, 'cupellation')
  for (const id of ['hedge_fund', 'hedge_fund', 'mavirus']) add(archives, id, 'discard')
  stepToRun(archives, 'archives')
  step(archives, 'continue')

  const encounter = rules()
  live(encounter, 'palisade', 'rd')
  install(encounter, 'malandragem').counters.power = 1
  for (let i = 0; i < 2; i++) install(encounter, 'malandragem')
  install(encounter, 'cleaver')
  encounter.active = 'runner'
  start(encounter)
  stepToRun(encounter, 'rd')

  function stepToRun(game: Match, server: string) {
    game.apply('runner', game.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!.key)
  }
  for (const [game, mode, code] of [[archives, 'skip-faceup', [-6, -5]], [encounter, 'skip-encounter', [12, -5]]] as const) {
    const v = game.project('runner'), skip = v.actions.at(-1)!
    assert.equal(skip.mode, mode)
    assert.equal(skip.pickPurpose, undefined)
    const moved = { ...v, actions: [skip, ...v.actions.slice(0, -1)] }
    for (const version of [9, 10, 11]) {
      const profile = { forced_passes: true, live_ice: true, subroutines: true, captions: true, run_history: true,
        access_links: true, current_links: true, structured_runs: version === 10, linked_choices: version === 11 }
      const read = (view: View) => {
        const history = new RunHistory(profile.structured_runs)
        history.afterStep(game)
        return policyObservation(view, decks['starter-corp'].cards, undefined, profile, history)
      }
      const normal = read(v), changed = read(moved)
      assert.deepEqual(normal.state.slice(44, 46), code)
      for (const rows of [changed.actions, changed.historyActions!]) rows.push(rows.shift()!)
      assert.deepEqual(changed, normal)
    }
  }
})

test('The packed policy frame matches the original wire layout for full and compact observations', () => {
  const corp = decks['starter-corp'], runner = decks['starter-runner']
  const game = new Match('packed', corp, runner)
  const v = game.project(game.actingSeat)
  const other = v.side === 'corp' ? runner.cards : corp.cards
  const previous = observation(v, other).actions[0]
  for (const row of [encode(v, other, {}, previous), observation(v, other, previous),
    observation(v, other, previous, true, true, true)]) {
    const { board, actions, state } = row
    const expected = Int16Array.from([board.length, actions.length, -1, 0, ...state,
      ...board.flat(), ...actions.flat(), ...board.map(() => -1)])
    assert.deepEqual(words(row), expected)
  }
})

test('Malformed rows cannot shift adjacent features or silently supply zeroes', () => {
  const vector = (n: number) => Array<number>(n).fill(1)
  const row = { state: vector(48), board: [vector(32)], actions: [vector(36)] }
  assert.throws(() => words({ ...row, board: [vector(31), vector(33)] }), /width/)
  assert.throws(() => words({ ...row, state: vector(47), actions: [vector(37)] }), /width/)
  assert.throws(() => words({ ...row, actions: [Array<number>(36)] }), /feature/)
  assert.throws(() => words({ ...row, actions: [] }), /counts/)
  assert.throws(() => words({ ...row, board: Array(32768).fill(row.board[0]) }), /counts/)
})

function historyView() {
  const game = fixture()
  put(game, 'spin_doctor', 'new')
  return decisionView(game, { phase: 'action', side: 'runner', options: basics(game, 'runner', []) })
}

test('typed ice effects remain visible without localized card references or disabled reasons', () => {
  const v = historyView(), list = decks['starter-corp'].cards
  const server = v.servers[0]
  server.ice = [{ uid: 'ice', id: 'palisade', subs: [
    { label: 'End the run.', broken: false, fired: false, subEffect: { end: 'run' } },
  ] }]
  const ice = server.ice[0], sub = ice.subs![0]
  const profile = { forced_passes: true, live_ice: true, subroutines: true, captions: true,
    run_history: true, access_links: true, current_links: true }
  const full = encode(v, list, {})
  const expected = policyObservation(v, list, undefined, profile, new RunHistory())
  function forbid<T extends object>(obj: T, ...keys: (keyof T)[]) {
    for (const key of keys) Object.defineProperty(obj, key, {
      enumerable: true, get() { throw Error('Read presentation field ' + String(key)) },
    })
  }
  forbid(v, 'unavailable', 'nextUnavailable', 'prohibitedRuns')
  forbid(server, 'label')
  forbid(ice, 'title')
  forbid(sub, 'label', 'labelMessage')
  for (const a of v.actions) forbid(a, 'terms', 'pickVerb', 'pickVerbMessage')
  assert.deepEqual(encode(v, list, {}), full)
  for (const project of [policyObservation, auditObservation]) {
    assert.deepEqual(project(v, list, undefined, profile, new RunHistory()), expected)
  }
  sub.broken = true
  const changed = policyObservation(v, list, undefined, profile, new RunHistory())
  assert.notDeepEqual(changed.board, expected.board)
  assert.deepEqual(auditObservation(v, list, undefined, profile, new RunHistory()), changed)
})

test('Only missing single-server plays and abilities receive the v2 destination in this menu', () => {
  const v = historyView(), other = decks['starter-corp'].cards
  v.servers[3].id = 'remote7'
  v.servers[0].ice = [{ uid: 'ice', id: 'palisade' }]
  v.runner.hand = [{ uid: 'event', id: 'bravado' }]
  v.rig = [{ uid: 'program', id: 'conduit' }]
  v.focus = { uid: 'away', id: 'sure_gamble' }
  const option: View['actions'][number] = { key: 'play', kind: 'play', card: 'event', label: 'Play', runTargets: ['remote7'] }
  v.actions = [
    option,
    { ...option, kind: 'ability', card: 'program', runTargets: ['rd'] },
    { ...option, kind: 'choice' },
    { ...option, runTargets: [] },
    { ...option, runTargets: ['remote7', 'rd'] },
    { ...option, runTargets: ['remote1'] },
    { ...option, target: 'ice' },
    { ...option, triggerSubject: 'away' },
    { ...option, server: 'hq' },
    { ...option, fixedServer: 'archives' },
    { ...option, kind: 'ability', dynamic: 'resource-action', abilityMode: 'run' },
    { ...option, kind: 'ability', dynamic: 'pump' },
  ]
  const base = accessRow(v), full = encode(v, other, {})
  const { historyActions, ...current } = observation(v, other, undefined, true, true, true, new RunHistory(), false, true, true)
  assert.deepEqual(historyActions, base.actions)
  const expected = structuredClone(base)
  for (const i of [0, 1, 10]) {
    assert.equal(base.actions[i][3], 0)
    for (const k of [3, 24, 25]) expected.actions[i][k] = full.actions[i][k]
    const target = current.board[current.actions[i][3] - 1]
    assert.equal(target[1], 14)
    assert.equal(v.servers[target[2] - 1].id, v.actions[i].runTargets![0])
  }
  assert.deepEqual(current, expected)
  assert.throws(() => observation(v, other, undefined, true, true, true, new RunHistory(), false, false, true))
})

test('Runner history counts observed target changes and reaches, never Corp observations', () => {
  const v = historyView(), history = new RunHistory(), list = decks['starter-corp'].cards
  const observe = (server?: string, phase = 'initiation') => {
    const view: View = { ...v, phase: server ? 'choice' : 'action', run: server ? { server, phase, position: 0 } : undefined }
    const row = observation(view, list, undefined, true, true, true, history)
    return row.board.filter(b => b[1] === 14).map(b => b.slice(16, 19))
  }
  assert.deepEqual(observe('hq')[0], [1, 0, 0])
  // An interleaved Corp prompt must neither reset nor count a target.
  const game = fixture()
  game.active = 'corp'
  const corp = decisionView(game, { phase: 'action', side: 'corp', options: basics(game, 'corp', []) })
  corp.turn++
  corp.run = { server: 'rd', phase: 'success', position: 0 }
  const other = decks['starter-runner'].cards
  assert.deepEqual(observation(corp, other, undefined, true, true, true, history),
    observation(corp, other, undefined, true, true, true))
  assert.deepEqual(observe('hq', 'approach-server')[0], [1, 0, 0])
  assert.deepEqual(observe('rd', 'success')[1], [1, 1, 0])
  assert.deepEqual(observe('hq', 'breach')[0], [2, 1, 0])
  assert.deepEqual(observe('archives', 'access')[2], [1, 1, 0])
  assert.deepEqual(observe()[2], [1, 1, 0])
  assert.deepEqual(observe('archives')[2], [2, 1, 0])
  v.turn++
  assert.deepEqual(observe('archives').slice(0, 3), [[0, 0, 0], [0, 0, 0], [1, 0, 0]])
})

test('Compact 10 counts typed starts and outcomes across passes without advancing root or action history', () => {
  const old = { live_ice: true, subroutines: true, captions: true, run_history: true, access_links: true,
    current_links: true, forced_passes: true }
  const profile = { ...old, structured_runs: true }
  const v = historyView(), list = decks['starter-corp'].cards
  const history = new RunHistory(true), legacy = new RunHistory()
  const step = (eventCount: number, events: BoardEvent[]) => history.afterStep({ transcript: {
    eventWindow(side) {
      assert.equal(side, 'runner')
      return { eventCount, events }
    },
  } })
  v.eventCount = 0
  const first = policyObservation(v, list, undefined, profile, history)
  assert.deepEqual(first, policyObservation(v, list, undefined, old, legacy))
  const prior = first.historyActions![0]
  const encode = () => policyObservation(v, list, prior, profile, history)
  assert.throws(() => policyObservation(v, list, prior, profile, legacy), /Mismatched/)
  const start: BoardEvent = { kind: 'run', side: 'runner', start: { server: 'hq' }, at: 0 }
  step(1, [start])
  step(1, [start])
  step(2, [start, start])
  step(3, [{ kind: 'run', side: 'runner', at: 0,
    redirect: { from: 'hq', fromIceAhead: 1, server: 'rd', iceAhead: 0 } }])
  step(4, [{ kind: 'successfulRun', at: 0, remote: false, outcome: { kind: 'success', server: 'rd', iceAhead: 0 } }])
  assert.throws(encode, /Stale Runner/)
  v.eventCount = 4
  const expected = policyObservation(v, list, prior, old, legacy)
  const sites = expected.board.filter(row => row[1] === 14)
  sites[0][16] = 2
  sites[1][17] = 1
  assert.deepEqual(encode(), expected)
  step(5, [{ kind: 'turn', side: 'corp', at: 0, turn: ++v.turn }])
  v.eventCount = 5
  assert.deepEqual(encode(), policyObservation(v, list, prior, old, legacy))
  assert.throws(() => step(7, [start]), /Incomplete Runner/)
})

test('Runner roots age only across consecutive action observations of the same projected handle', () => {
  const v = historyView(), history = new RunHistory(), list = decks['starter-corp'].cards
  const observe = () => observation(v, list, undefined, true, true, true, history)
  const age = () => observe().board.find(b => b[1] === 16)![17]
  const root = v.servers.find(s => s.root.length)!.root
  const a = root[0], b = { ...a, uid: 'fresh' }
  assert.equal(age(), 0)
  v.turn += 2
  v.phase = 'choice'
  root[0] = b
  assert.equal(age(), 0)
  root[0] = a
  assert.equal(age(), 2)
  v.phase = 'action'
  root[0] = b
  assert.equal(age(), 0)
  v.turn++
  root.push(a)
  v.successfulRun = true
  v.centralRuns = ['hq', 'archives']
  const row = observe(), previous = observation(v, list, undefined, true, true, true)
  assert.deepEqual(row.board.filter(r => r[1] === 16).map(r => r[17]), [1, 0])
  assert.deepEqual(row.state.slice(28, 32), [1, 1, 0, 1])
  row.state.fill(0, 28, 32)
  row.board.find(r => r[1] === 16)![17] = 0
  assert.deepEqual(row, previous)
  assert.throws(() => observation(v, list, undefined, true, true, false, history), /requires captions/)
})

function accessView(): View {
  const v = historyView()
  const id = 'spin_doctor'
  v.phase = 'access'
  v.accessing = { id, from: 'remote1', index: 1 }
  v.focus = { uid: 'accessed', id }
  v.actions = [
    { key: 'trash', kind: 'choice', label: 'Trash', access: 'trash' },
    { key: 'leave', kind: 'choice', label: 'Leave', access: 'leave' },
  ]
  v.corp.hand = [{ uid: 'in-hq', id }, { uid: 'hidden-1' }]
  v.corp.discard = [{ uid: 'archived', id }]
  v.servers[3].root = [{ uid: 'first', id }, { uid: 'accessed', seenId: id }]
  return v
}

const accessRow = (v: View, links = true, previous?: number[]) =>
  observation(v, decks['starter-corp'].cards, previous, true, true, true, new RunHistory(), false, links)

test('Linked access tools shed provisional ordinals in the current menu and seat history', () => {
  const v = accessView(), other = decks['starter-corp'].cards
  const base = { current_links: true, access_links: true, live_ice: true, subroutines: true,
    captions: true, run_history: true, forced_passes: true }
  const profile = { ...base, linked_choices: true }
  const choice = (key: string, accessUid: string) => ({ ...v.actions[0], key, accessUid, accessSource: 'gourmand' })
  v.rig = [{ uid: 'first-tool', id: 'gourmand' }, { uid: 'second-tool', id: 'gourmand' }]
  v.actions = [choice('one', 'first-tool'), choice('two', 'second-tool')]
  const old = policyObservation(v, other, undefined, base, new RunHistory())
  assert.deepEqual(old.actions.map(a => a[21]), [1, 2])
  const read = (view: View, prev?: number[]) => policyObservation(view, other, prev, profile, new RunHistory())
  const a = read(v), b = read({ ...v, actions: [...v.actions].reverse() })
  assert.notEqual(a.actions[0][2], a.actions[1][2])
  assert.deepEqual(a.actions.map(r => r[21]), [0, 0])
  assert.deepEqual(a.actions, b.actions.reverse())
  assert.deepEqual(a.historyActions!.map(r => r[21]), [0, 0])
  assert.deepEqual(read(v, a.historyActions![0]), read(v, b.historyActions![1]))
  // Leave genuinely anonymous answers distinguishable within each visible group.
  v.actions.push(choice('third', 'first-tool'), choice('fourth', 'first-tool'))
  const grouped = read(v)
  for (const rows of [grouped.actions, grouped.historyActions!])
    assert.deepEqual(rows.map(r => r[21]), [1, 0, 2, 3])
})

test('Access links bind only basic choices to the focused copy and carry its position into seat history', () => {
  const v = accessView()
  v.actions.push(
    { ...v.actions[0], key: 'tool', accessUid: 'tool' },
    { ...v.actions[0], key: 'source', accessSource: 'carnivore' },
    { ...v.actions[0], key: 'ability', access: 'ability' },
    { ...v.actions[1], key: 'destination', server: 'hq' },
  )
  const base = accessRow(v, false), linked = accessRow(v)
  const access = base.board.findIndex(r => r[1] === 18) + 1
  const root = base.board.findIndex(r => r[1] === 16 && r[3] === 2) + 1
  assert.ok(root && access)
  assert.deepEqual(base.actions.map(a => a[2]), Array(6).fill(access))
  for (const i of [0, 1, 5]) {
    const row = base.actions[i]
    row[2] = root
    // An explicit destination still takes precedence over the new source.
    row.splice(24, 2, ...(i === 5 ? [1, 0] : [4, 2]))
  }
  assert.deepEqual(linked, base)
  const previous = accessRow(v, true, linked.actions[1]).board.find(r => r[1] === 22)!
  assert.deepEqual(previous.slice(4, 6), [4, 2])
  assert.deepEqual(previous.slice(20, 22), [0, 0])
})

test('HQ and Archives identify an exposed agenda even after hosted children and duplicate prints', () => {
  for (const from of ['hq', 'archives']) {
    const v = accessView()
    const id = 'offworld_office'
    v.accessing = { id, from, index: 1 }
    v.focus = { uid: 'agenda', id }
    v.actions = [{ key: 'steal', kind: 'choice', label: 'Steal', access: 'steal' }]
    const pile = from === 'hq' ? v.corp.hand : v.corp.discard
    pile.push({ uid: 'copy', id, hosted: [{ uid: 'child', id }] }, v.focus)
    const linked = accessRow(v), expected = encode(v, decks['starter-corp'].cards, {})
    const source = linked.actions[0][2]
    assert.equal(source, expected.actions[0][2])
    assert.equal(linked.board[source - 1][1], from === 'hq' ? 5 : 7)
    assert.equal(linked.board[source - 2][1], 17)
    assert.deepEqual(linked.actions[0].slice(24, 26), [0, 0])
    assert.ok(linked.board.some(r => r[1] === 18))
  }
})

test('Access links preserve compact 6 for hidden, missing, mismatched and unrelated sources', () => {
  const v = accessView()
  const same = (view: View) => assert.deepEqual(accessRow(view), accessRow(view, false))
  same({ ...v, phase: 'choice' })
  same({ ...v, side: 'corp', decision: 'corp' })
  same({ ...v, focus: undefined })
  same({ ...v, focus: { ...v.focus!, uid: 'hidden-1' } })
  same({ ...v, focus: { ...v.focus!, uid: 'in-deck' }, accessing: { ...v.accessing!, from: 'rd' } })
  v.servers[3].root[1] = { uid: 'accessed' }
  same(v)
  v.servers[3].root[1] = { uid: 'accessed', id: 'palisade' }
  same(v)
  assert.throws(() => observation(v, {}, undefined, true, true, true, undefined, false, true), /require run history/)
  assert.throws(() => observation(v, {}, undefined, true, true, true, new RunHistory(), true, true), /without Corp text/)
})
