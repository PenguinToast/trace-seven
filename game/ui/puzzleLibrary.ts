import { formatMessage, type Translate } from './i18n/messages.ts'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { cards } from '../catalog.ts'
import { guestExpired, replayExpired, type Brief } from '../protocol.ts'
import type { WinCondition } from '../outcomes.ts'
import { english } from '../engine/messages.ts'
import { puzzleGoalMessage } from '../puzzles/messages.ts'
import type { PuzzleListing } from '../puzzles/listing.ts'
import { normalize } from '../searchText.ts'
import type { Language } from './i18n/translator.ts'

export const levels = ['Introductory', 'Intermediate', 'Advanced', 'Expert']
export const goals = { steal: 'Steal', score: 'Score', points: 'Agenda points', flatline: 'Flatline', trash: 'Trash cards' }
export const statuses = { unsolved: 'Unsolved', new: 'Unplayed', live: 'In progress', retry: 'Attempted', solved: 'Solved' }
export type Filters = {
  side: '' | PuzzleListing['side']
  level: number
  goal: '' | keyof typeof goals
  status: '' | keyof typeof statuses
  query: string
}
export const allPuzzles: Filters = { side: '', level: 0, goal: '', status: '', query: '' }
export const puzzlePageSize = 18
export type PuzzleVisit = { section?: 'community' | 'mine'; loaded?: number; filters: Filters; top: number; page?: number; daily?: number; slot?: number | 'shuffle' }

export function puzzleTitle(p: PuzzleListing, t: Translate) {
  return isCommunityPuzzle(p.id) ? p.title : t(p.title)
}

export function puzzleDuration(p: PuzzleListing, t: Translate) {
  return p.turns && p.turns > 1 ? t('{n} turns', { n: p.turns }) : t('One turn')
}

export function puzzleFailure(p: PuzzleListing, condition?: WinCondition) {
  if (condition === 'turnEnded') return (p.turns ?? 1) > 1 ? 'Out of turns' : 'Turn ended'
  return condition === 'flatline' ? 'Flatlined' : 'Goal missed'
}

export const dayMs = 86400000
export const utcDay = (time = Date.now()) => Math.floor(time / dayMs)

// Rotate within each pool before repeating a position. Open on alternate
// sides, switch for the second puzzle and finish on Advanced or Expert.
export function dailyThree(puzzles: PuzzleListing[], day: number) {
  const first = day % 2 ? 'corp' : 'runner'
  const round = Math.floor(day / 2)
  const pick = (pool: PuzzleListing[]) => pool[round % pool.length]
  return [
    pick(puzzles.filter(p => p.difficulty === 1 && p.side === first)),
    pick(puzzles.filter(p => p.difficulty === 2 && p.side !== first)),
    pick(puzzles.filter(p => p.difficulty === (day % 2 ? 4 : 3))),
  ]
}

export function puzzleProgress(games: Brief[], day: number) {
  const done = new Set<string>()
  const today = new Set<string>()
  const attempts = new Map<string, Brief>()
  for (const g of games) {
    if (!g.puzzle || guestExpired(g)) continue
    if (g.solved) done.add(g.puzzle)
    if (g.puzzleSolvedAt && utcDay(g.puzzleSolvedAt) === day) today.add(g.puzzle)
    if (!replayExpired(g) && !attempts.has(g.puzzle)) attempts.set(g.puzzle, g)
  }
  function status(p: PuzzleListing) {
    if (done.has(p.id)) return 'solved'
    const attempt = attempts.get(p.id)
    return !attempt ? 'new' : attempt.winner ? 'retry' : 'live'
  }
  return { done, today, status }
}

type PuzzleLanguage = Pick<Language, 'card' | 't' | 'translate'>
const original: PuzzleLanguage = { t: formatMessage, card: c => c, translate: english }

const indexes = new WeakMap<PuzzleLanguage, WeakMap<PuzzleListing, string>>()
function searchable(p: PuzzleListing, language: PuzzleLanguage) {
  let titles = indexes.get(language)
  if (!titles) indexes.set(language, titles = new WeakMap())
  if (!titles.has(p)) {
    const names = p.cards.flatMap(id => {
      const local = language.card(cards[id])
      return [cards[id].title, local.title, local.alias]
    })
    const goal = puzzleGoalMessage(p)
    titles.set(p, normalize([p.title, english(goal), puzzleTitle(p, language.t), 'author' in p ? p.author : '', language.translate(goal), ...names].join(' ')))
  }
  return titles.get(p)!
}

export function matchingPuzzles(puzzles: PuzzleListing[], filters: Filters, progress: ReturnType<typeof puzzleProgress>, language = original) {
  const { side, level, goal, status, query } = filters
  const search = normalize(query)
  return puzzles.filter(p =>
    (!side || p.side === side) && (!level || p.difficulty === level) && (!goal || p.target.kind === goal) &&
    (!status || (status === 'unsolved' ? !progress.done.has(p.id) : progress.status(p) === status)) &&
    (!search || searchable(p, language).includes(search)))
}

export function nextPuzzle(puzzles: PuzzleListing[], current: string, games: Brief[], visit?: PuzzleVisit, day = utcDay(), language = original) {
  const progress = puzzleProgress(games, day)
  if (visit?.daily === day) return dailyThree(puzzles, day).find(p => p.id !== current && !progress.today.has(p.id))
  const i = puzzles.findIndex(p => p.id === current)
  if (i < 0) return
  const remaining = [...puzzles.slice(i + 1), ...puzzles.slice(0, i)].filter(p => !progress.done.has(p.id))
  if (visit && visit.daily === undefined) {
    const matches = matchingPuzzles(puzzles, visit.filters, progress, language)
    return remaining.find(p => matches.includes(p))
  }
  return remaining.find(p => p.difficulty === puzzles[i].difficulty) ?? remaining[0]
}
