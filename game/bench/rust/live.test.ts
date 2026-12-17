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
import { compact, words } from './tensor.ts'

const opponent = decks['starter-corp'].cards

test('native public subroutine previews match the current registry, including conditional ends', () => {
  const expected = previews()
  assert.deepEqual(JSON.parse(readFileSync(new URL('./preview.json', import.meta.url), 'utf8')), expected)
  assert.deepEqual(expected.ice.diviner, [[1, 1, 0, 0, 0, 0]])
  assert.deepEqual(expected.after, [1, 0, 0, 0, 1, 0])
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
    enrich(v, result)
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
