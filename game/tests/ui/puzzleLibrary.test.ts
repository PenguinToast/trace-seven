import test from 'node:test'
import assert from 'node:assert/strict'
import type { Brief } from '../../protocol.ts'
import { puzzles } from '../../puzzles/index.ts'
import { cardLanguage } from '../../ui/i18n/cards.ts'
import { allPuzzles, dayMs, dailyThree, matchingPuzzles, nextPuzzle, puzzleGoal, puzzleProgress, utcDay } from '../../ui/puzzleLibrary.ts'

const day = utcDay(Date.UTC(2026, 11, 4))
const midnight = day * dayMs
function game(puzzle: string, extra: Partial<Brief>): Brief {
  return { id: puzzle, title: puzzle, puzzle, at: 0, side: 'corp', branch: 0, revision: 1, rematch: false, share: false, shared: false, ...extra }
}

test('The daily rotation covers the library, switches sides and includes a harder finish', () => {
  const included = new Set<string>()
  for (let d = day; d < day + 2 * puzzles.length; d++) {
    const [a, b, c] = dailyThree(d)
    assert.notEqual(a.side, b.side)
    assert.equal(a.difficulty, 1)
    assert.equal(b.difficulty, 2)
    assert.ok(c.difficulty >= 3)
    for (const p of [a, b, c]) included.add(p.id)
  }
  assert.equal(included.size, puzzles.length)
})

test('Daily credit uses the last solve, independently of permanent solves, rewinds and guest expiry', () => {
  const [a, b, c] = dailyThree(day)
  const games = [
    game(a.id, { solved: true, puzzleSolvedAt: midnight - 1 }),
    game(b.id, { solved: true, puzzleSolvedAt: midnight }),
    game(c.id, { solved: true, puzzleSolvedAt: midnight, guestExpiresAt: 1 }),
    game('other', { solved: true }),
  ]
  const visit = { filters: allPuzzles, top: 0, daily: day }
  const progress = puzzleProgress(games, day)
  assert.deepEqual(progress.done, new Set([a.id, b.id, 'other']))
  assert.deepEqual(progress.today, new Set([b.id]))
  assert.equal(nextPuzzle(c.id, games, visit, day), a)
  games.unshift(game(a.id, { solved: true, puzzleSolvedAt: midnight + 1 }))
  assert.equal(nextPuzzle(c.id, games, visit, day), undefined)
  assert.equal(puzzleProgress(games, day + 1).today.size, 0)
})

test('Search includes the cards in a position and Next respects the active practice set', () => {
  const games = [game('wet-paint', { solved: true, replayExpired: true }), game('wet-paint', {})]
  const progress = puzzleProgress(games, day)
  const filters = { ...allPuzzles, level: 4, side: 'runner' as const, goal: 'trash' as const }
  assert.equal(matchingPuzzles({ ...allPuzzles, query: 'Pichacao' }, progress).some(p => p.id === 'wet-paint'), true)
  assert.deepEqual(matchingPuzzles(filters, progress).map(p => p.id), ['controlled-burn'])
  assert.equal(nextPuzzle('controlled-burn', games, { filters, top: 0 }), undefined)
  assert.equal(nextPuzzle('leapfrog', games, { filters: { ...filters, goal: '' }, top: 0 })?.side, 'runner')
  assert.equal(matchingPuzzles({ ...allPuzzles, status: 'unsolved' }, progress).length, puzzles.length - 1)
})

test('Translated goals and card names stay searchable when advancing in a filtered practice set', () => {
  const [first, second] = puzzles
  const language = {
    card: cardLanguage('es').card,
    t: (key: string) => key === first.goal ? 'Roba Offworld Office del servidor 1.' :
      key === second.goal ? 'Roba ambos planes.' : key,
  }
  assert.equal(puzzleGoal(first, language), 'Roba Oficina Extraterrestre del servidor 1.')
  const progress = puzzleProgress([], day)
  for (const query of ['Fondo de Cobertura', 'Fondos de Riesgo', 'Hedge Fund', 'Oficina Extraterrestre', 'Cover Charge'])
    assert.equal(matchingPuzzles({ ...allPuzzles, query }, progress, language)[0], first)
  const filters = { ...allPuzzles, query: 'roba' }
  assert.equal(nextPuzzle(first.id, [], { filters, top: 0 }, day, language), second)
  assert.equal(matchingPuzzles(filters, progress).includes(second), false)
})
