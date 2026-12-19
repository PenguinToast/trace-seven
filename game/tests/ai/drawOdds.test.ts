import assert from 'node:assert/strict'
import test from 'node:test'
import { drawOdds } from '../../ai/drawOdds.ts'

function close(actual: number, expected: number) {
  assert.ok(Math.abs(actual - expected) < 1e-11, `${actual} ≠ ${expected}`)
}

test('a stronger pair supersedes a useful single, and each known copy pays for one piece', () => {
  const pool = { biotic_labor: 1, project_vitruvius: 1, hedge_fund: 1 }
  const fixed = ['biotic_labor']
  const hits = [
    { needs: ['project_vitruvius'], value: 9 },
    { needs: ['biotic_labor', 'project_vitruvius'], value: 21 },
    { needs: ['biotic_labor', 'biotic_labor', 'project_vitruvius'], value: 30 },
  ]
  const two = drawOdds(pool, 3, 2, fixed, hits, -3)
  close(two.probability, 2 / 3)
  close(two.score, 16)
  assert.deepEqual(two.probable, [0, 1 / 3, 1 / 3])
  const one = drawOdds(pool, 3, 1, fixed, hits, 2)
  close(one.probability, 1 / 3)
  close(one.score, 25 / 3)
  assert.ok(two.score > one.score)
})

test('overlapping plans match exhaustive physical draws, including ties, surplus copies and known cards', () => {
  const pool = { a: 3, b: 2, c: 1, d: 1, e: 1, f: 1, g: 1, h: 1, junk: 2 }
  const deck = Object.entries(pool).flatMap(([id, n]) => Array<string>(n).fill(id))
  const singles = ['a', 'd', 'a', 'f', 'h'].map((id, i) => ({ needs: [id], value: 6 + i }))
  const combos = ['ae', 'ae', 'bgg', 'abc', 'ba', 'aaa', 'bb', 'bd', 'x'].map((ids, i) =>
    ({ needs: ids.split(''), value: 20 - Math.floor(i / 2) }))
  for (const hits of [singles, [...singles, ...combos]]) for (const fixed of [[], ['b', 'g', 'd']]) {
    const totals = Array.from({ length: deck.length + 1 }, () => ({
      mass: hits.map(() => 0), score: 0, hands: 0, found: 0,
    }))
    for (let bits = 0; bits < 2 ** deck.length; bits++) {
      const drawn = deck.filter((_, i) => bits & (1 << i))
      const bucket = totals[drawn.length]
      let best = -1
      for (const [i, hit] of hits.entries()) {
        if (best >= 0 && hit.value <= hits[best].value) continue
        const hand = [...fixed, ...drawn]
        if (hit.needs.every(id => {
          const at = hand.indexOf(id)
          if (at < 0) return false
          hand.splice(at, 1)
          return true
        })) best = i
      }
      bucket.hands++
      bucket.score += best < 0 ? -2 : hits[best].value
      if (best >= 0) {
        bucket.found++
        bucket.mass[best]++
      }
    }
    for (const [draws, t] of totals.entries()) {
      const actual = drawOdds(pool, deck.length, draws, fixed, hits, -2)
      close(actual.score, t.score / t.hands)
      close(actual.probability, t.found / t.hands)
      t.mass.forEach((n, i) => close(actual.probable[i], n / t.hands))
    }
  }
})
