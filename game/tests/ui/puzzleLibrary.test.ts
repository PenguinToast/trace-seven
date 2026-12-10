import test from 'node:test'
import assert from 'node:assert/strict'
import type { Brief } from '../../protocol.ts'
import { puzzles as published } from '../../puzzles/index.ts'
import { puzzleListing } from '../../puzzles/listing.ts'
import { puzzleGoalMessage } from '../../puzzles/messages.ts'
import { language as localize } from '../../ui/i18n/translator.ts'
import { allPuzzles, dayMs, dailyThree, matchingPuzzles, nextPuzzle, puzzleProgress, utcDay } from '../../ui/puzzleLibrary.ts'

const puzzles = published.map(puzzleListing)
const day = utcDay(Date.UTC(2026, 11, 4))
const midnight = day * dayMs
function game(puzzle: string, extra: Partial<Brief>): Brief {
  return { id: puzzle, title: puzzle, puzzle, at: 0, side: 'corp', branch: 0, revision: 1, rematch: false, share: false, shared: false, ...extra }
}

test('The daily rotation covers the library, switches sides and includes a harder finish', () => {
  const included = new Set<string>()
  for (let d = day; d < day + 2 * puzzles.length; d++) {
    const [a, b, c] = dailyThree(puzzles, d)
    assert.notEqual(a.side, b.side)
    assert.equal(a.difficulty, 1)
    assert.equal(b.difficulty, 2)
    assert.ok(c.difficulty >= 3)
    for (const p of [a, b, c]) included.add(p.id)
  }
  assert.equal(included.size, puzzles.length)
})

test('Daily credit uses the last solve, independently of permanent solves, rewinds and guest expiry', () => {
  const [a, b, c] = dailyThree(puzzles, day)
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
  assert.equal(nextPuzzle(puzzles, c.id, games, visit, day), a)
  games.unshift(game(a.id, { solved: true, puzzleSolvedAt: midnight + 1 }))
  assert.equal(nextPuzzle(puzzles, c.id, games, visit, day), undefined)
  assert.equal(puzzleProgress(games, day + 1).today.size, 0)
})

test('Search includes the cards in a position and Next respects the active practice set', () => {
  const games = [game('wet-paint', { solved: true, replayExpired: true }), game('wet-paint', {})]
  const progress = puzzleProgress(games, day)
  const filters = { ...allPuzzles, level: 4, side: 'runner' as const, goal: 'trash' as const }
  assert.equal(matchingPuzzles(puzzles, { ...allPuzzles, query: 'Pichacao' }, progress).some(p => p.id === 'wet-paint'), true)
  assert.deepEqual(matchingPuzzles(puzzles, filters, progress).map(p => p.id), ['controlled-burn'])
  assert.equal(nextPuzzle(puzzles, 'controlled-burn', games, { filters, top: 0 }), undefined)
  assert.equal(nextPuzzle(puzzles, 'leapfrog', games, { filters: { ...filters, goal: '' }, top: 0 })?.side, 'runner')
  assert.equal(matchingPuzzles(puzzles, { ...allPuzzles, status: 'unsolved' }, progress).length, puzzles.length - 1)
})

test('Translated goals and card names stay searchable when advancing in a filtered practice set', () => {
  const [first, second] = puzzles
  const language = localize('es', {
    'Steal {card} from {server}.': 'Roba {card} de {server}.',
    'Steal {n} agendas.': 'Roba {n} planes.',
    'Server {n}': 'Servidor {n}',
  })
  assert.equal(language.translate(puzzleGoalMessage(first)), 'Roba Oficina Extraterrestre de Servidor 1.')
  const progress = puzzleProgress([], day)
  for (const query of ['Fondo de Cobertura', 'Fondos de Riesgo', 'Hedge Fund', 'Oficina Extraterrestre', 'Cover Charge'])
    assert.equal(matchingPuzzles(puzzles, { ...allPuzzles, query }, progress, language)[0], first)
  const filters = { ...allPuzzles, query: 'roba' }
  assert.equal(nextPuzzle(puzzles, first.id, [], { filters, top: 0 }, day, language), second)
  assert.equal(matchingPuzzles(puzzles, filters, progress).includes(second), false)
})

test('Imported positions can be found and played next within the chosen turn limit', () => {
  const opening = puzzles[0]
  const multi = { ...opening, id: 'later', turns: 2 }
  const longer = { ...opening, id: 'much-later', turns: 3 }
  const catalog = [multi, opening, longer]
  const progress = puzzleProgress([], day)
  const filters = { ...allPuzzles, turns: 'multi' as const }
  assert.deepEqual(matchingPuzzles(catalog, filters, progress), [multi, longer])
  assert.deepEqual(matchingPuzzles(catalog, { ...filters, turns: 'one' }, progress), [opening])
  assert.equal(nextPuzzle(catalog, multi.id, [], { filters, top: 0 }, day), longer)
  assert.equal(nextPuzzle(catalog, multi.id, [game(longer.id, { solved: true })], { filters, top: 0 }, day), undefined)
})

test('A translated goal keeps its count, named card and server even when the language puts the server first', () => {
  const p = { ...puzzles[0], target: { kind: 'steal' as const, count: 2, card: 'offworld_office', server: 'rd' } }
  const language = localize('ja', { 'Steal {card} from {server}.': '{server}から{card}を盗む。' })
  const parts = language.parts(puzzleGoalMessage(p))
  assert.equal(parts[0].server, 'R&D')
  assert.equal(parts.find(part => part.id)?.id, p.target.card)
  assert.match(language.translate(puzzleGoalMessage(p)), /2 × /)
})
