import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { cards, decks } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { fixture, next, play, put, rez, run } from '../../tests/rulings/rigCases.ts'
import { encode } from '../neural/encode2.ts'
import { enrich } from './live.ts'
import { previews } from './preview.ts'
import { compact, policyObservation, RunHistory, words } from './tensor.ts'

const opponent = decks['starter-corp'].cards

test('native public subroutine previews match the current registry, including conditional ends', () => {
  const expected = previews()
  assert.deepEqual(JSON.parse(readFileSync(new URL('./preview.json', import.meta.url), 'utf8')), expected)
  assert.deepEqual(expected.ice.diviner, [[1, 1, 0, 0, 0, 0]])
  assert.deepEqual(expected.after, [1, 0, 0, 0, 1, 0])
  assert.deepEqual(expected.details.bloop[0], [1, 0, 0])
  assert.deepEqual(expected.details.f2p[0], [0, 1, 0])
  assert.deepEqual(expected.details.envelopment.at(-1), [0, 0, 1])
})

test('a real partial break restores strength, current ice, live ends and indexed targets from the full encoder', () => {
  const g = fixture()
  rez(g, 'bran_1_0')
  put(g, 'cleaver')
  let pumps = 0, broken = 0, previous: number[] | undefined
  play(g.makeRun('hq'), d => {
    const v = decisionView(g, d)
    const row = compact(v, opponent, previous)
    const full = encode({ ...v, focus: undefined }, opponent, {}, previous)
    const size = words(row).length
    enrich(v, row)
    assert.equal(words(row).length, size)
    const detailed = compact(v, opponent, previous)
    enrich(v, detailed, true)
    assert.deepEqual(detailed.actions, row.actions)
    assert.deepEqual(detailed.board.slice(0, row.board.length), row.board)
    assert.deepEqual(detailed.board.slice(row.board.length), full.board.filter(b => b[1] === 24))
    const ice = row.board.findIndex(b => b[1] === 15)
    assert.equal(row.board[ice][16], 1)
    for (const [i, b] of row.board.entries()) {
      if (b[1] === 13 || b[1] === 15) assert.deepEqual(b.slice(12, 17), full.board[i].slice(12, 17))
      if (b[1] === 22) assert.deepEqual(b.slice(4, 6), previous!.slice(24, 26))
    }
    for (const [i, a] of v.actions.entries()) {
      if (!a.dynamic && !a.breakCount && a.subIndex === undefined) continue
      const candidate = row.actions[i]
      assert.equal(candidate[3], ice + 1)
      for (const k of [3, 21, 24, 25, 26, 27, 28, 29, 30]) assert.equal(candidate[k], full.actions[i][k])
    }
    if (v.actions.some(a => a.subIndex !== undefined)) {
      const profile = { current_links: true, access_links: true, live_ice: true, subroutines: true,
        captions: true, run_history: true, forced_passes: true, linked_choices: true }
      const linked = policyObservation(v, opponent, previous, profile, new RunHistory())
      for (const [i, a] of v.actions.entries()) if (a.subIndex !== undefined) {
        assert.equal(linked.actions[i][21], full.actions[i][21])
        assert.equal(linked.historyActions![i][21], full.actions[i][21])
      }
    }
    const chosen = (() => {
      if (d.phase === 'choice') {
        if (!broken++) return v.actions.findIndex(a => a.subIndex === 1)
        assert.deepEqual(row.board[ice].slice(13, 15), [2, 1])
        assert.deepEqual(row.actions.filter(a => a[12]).map(a => [a[12], a[21]]), [[1, 0], [3, 1]])
        return v.actions.findIndex(a => a.mode === 'done')
      }
      if (pumps < 3) {
        pumps++
        return v.actions.findIndex(a => a.dynamic === 'pump')
      }
      return broken ? next(d) : v.actions.findIndex(a => a.kind === 'ability' && a.breakCount)
    })()
    previous = row.actions[chosen]
    return chosen
  })
  assert.equal(broken, 2)
})

test('an unrezzed ice is targetable without revealing its strength or live subroutines', () => {
  const g = fixture()
  const ice = put(g, 'bran_1_0', 'hq')
  run(g, ice)
  const view = () => decisionView(g, { phase: 'approach-ice', side: 'runner',
    options: [{ kind: 'continue', label: 'Continue', labelMessage: msg('Continue') }] })
  const observation = () => {
    const v = view()
    const result = compact(v, opponent)
    enrich(v, result, true)
    return result
  }
  const before = observation()
  assert.deepEqual(before.board.find(b => b[1] === 15)!.slice(12, 17), [0, 0, 0, 0, 1])
  Object.assign(ice, { id: 'ping', card: cards.ping })
  g.corp.deck.reverse()
  assert.deepEqual(observation(), before)
  ice.marks.runnerSeen = 1
  const seen = observation().board.find(b => b[1] === 15)!
  assert.ok(seen[0] > 0)
  assert.deepEqual(seen.slice(12, 17), [0, 0, 0, 0, 1])
  assert.ok(!observation().board.some(b => b[1] === 24))
})

test('appended rows retain fired, granted and printed effects on each publicly visible host', () => {
  const g = fixture()
  const wall = rez(g, 'envelopment', 'rd')
  rez(g, 'bloop', 'hq')
  put(g, 'f2p', 'archives')
  const r = run(g, wall)
  r.subs[1].fired = true
  for (const side of ['corp', 'runner'] as const) {
    const v = decisionView(g, { phase: 'movement', side,
      options: [{ kind: 'continue', label: 'Continue', labelMessage: msg('Continue') }] })
    const other = decks[side === 'runner' ? 'starter-corp' : 'starter-runner'].cards
    const row = compact(v, other)
    const n = row.board.length
    enrich(v, row, true)
    const facts = row.board.slice(n)
    assert.deepEqual(facts, encode(v, other, {}).board.filter(b => b[1] === 24))
    assert.equal(facts.length, side === 'runner' ? 8 : 10)
    for (const fact of facts) {
      const ice = row.board[fact[20] - 1], server = row.board[fact[21] - 1]
      assert.deepEqual([ice[0], ice[1], server[1], server[2]], [fact[0], 15, 14, fact[2]])
    }
    const current = facts.filter(b => b[17])
    assert.deepEqual(current.map(b => b[6]), [1, 1, 1, 1, 0])
    assert.equal(current[1][5], 1)
    assert.equal(current[4][15], 1)
    assert.equal(facts[0][9], 1)
    assert.equal(facts.some(b => b[14]), side === 'corp')
  }
})

test('viewed deck positions survive as previous actions without erasing ordinary choice ordinals', () => {
  const g = fixture()
  const option = { kind: 'choice', label: 'Choose', labelMessage: msg('Choose') }
  const v = decisionView(g, { phase: 'choice', side: 'runner', options: [option, option] })
  const a = compact(v, opponent)
  enrich(v, a)
  assert.deepEqual(a.actions.map(row => [row[11], row[21]]), [[0, 1], [0, 2]])
  v.actions[0].deckPosition = 2
  const b = compact(v, opponent)
  enrich(v, b)
  const previous = compact(v, opponent, b.actions[0]).board.find(row => row[1] === 22)!
  assert.deepEqual([previous[9], previous[17]], [2, 1])
})
