import { standardFinish, winCondition } from '../outcomes.ts'
import { retiredChapter, type Brief } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { Chapter } from './script.ts'
import type { LessonKey } from './lessons.ts'

export type Exercise = {
  key: LessonKey
  side: Side
  section?: string
  name: string
  learns: string
} & (
  | { chapter: number; setup?: never }
  | { chapter?: never; setup: 'starter' | Pick<Chapter, 'mission' | 'deck' | 'enemyDeck' | 'fullGame'> }
)

// Course order is independent of the saved lesson's seat, chapter and deal.
// Pair the same agenda and the same ice across the table before free play.
export const course: Exercise[] = [
  {
    section: 'See both hands',
    key: 'firstRun', side: 'runner',
    setup: { mission: 'theft', deck: 'boosted-runner', enemyDeck: 'boosted-corp' },
    name: 'Steal your first agenda',
    learns: 'Run HQ, the Corp’s hand. No ice protects it. Steal one agenda to finish this lesson.',
  },
  {
    key: 'corpIntro', side: 'corp', chapter: 4,
    name: 'Protect an agenda',
    learns: 'Build a remote server, install Offworld Office and stop the Runner long enough to score it.',
  },
  {
    key: 'runnerIntro', side: 'runner', chapter: 1,
    name: 'Get past a barrier',
    learns: 'Draw and install your first icebreaker to get past a barrier. Then plan your own run on Archives.',
  },
  {
    section: 'Private hands',
    key: 'runnerBreakers', side: 'runner',
    setup: { mission: 'receipt', deck: 'boosted-runner', enemyDeck: 'boosted-corp' },
    name: 'Match breakers to ice',
    learns: 'Hands are private now. Choose which programs to keep and which subroutines to break.',
  },
  {
    key: 'runnerTerms', side: 'runner', chapter: 2,
    name: 'Search the Corp’s deck',
    learns: 'Try the third kind of breaker. Use Conduit to see more of the Corp’s deck and plan a run yourself.',
  },
  {
    section: 'Tags and damage',
    key: 'corpFlatline', side: 'corp', chapter: 7,
    name: 'Catch a tagged Runner',
    learns: 'Catch the Runner on their last click. See how the Corp can win without scoring.',
  },
  {
    key: 'runnerTrace', side: 'runner', chapter: 3,
    name: 'Cover your tracks',
    learns: 'Face Ping from the other side. Steal an agenda and leave time to clear your tags.',
  },
  {
    section: 'Play to the finish',
    key: 'corpGame', side: 'corp', setup: 'starter',
    name: 'First Corp game',
    learns: 'Decide where to install ice and when to score. Play a starter game to 6 agenda points.',
  },
  {
    key: 'runnerGame', side: 'runner', setup: 'starter',
    name: 'First Runner game',
    learns: 'Read the Corp’s moves. Is the card behind the ice an agenda or an ambush? Play to 6 agenda points.',
  },
]

export const introduction = (side: Side) => course.find(e => e.side === side)!
// Older clients and saves identify a lesson by seat and chapter. Without
// a chapter they always mean the starter game for that seat.
export const lessonFor = (side: Side, chapter?: number) =>
  course.find(e => e.side === side && (chapter === undefined ? e.setup === 'starter' : e.chapter === chapter))

export function exercise(b: Brief) {
  if (b.runId !== 'lessons' || retiredChapter(b)) return
  return b.lesson ? course.find(e => e.key === b.lesson) : lessonFor(b.side, b.chapter)
}

export function pendingLesson(games: Brief[], key: LessonKey) {
  return games.find(b => !b.winner && !b.olderLessonDeal && exercise(b)?.key === key)
}

// The short exercises have objectives. In the last two games, learning
// to play through to a normal ending counts even if your opponent wins.
export function completedLesson(b: Brief) {
  return !!b.winner && (b.winner === b.side || (exercise(b)?.setup === 'starter' &&
    standardFinish(winCondition(b))))
}

export function courseProgress(games: Brief[]) {
  const complete = new Set<Exercise>()
  for (const b of games) {
    const lesson = exercise(b)
    if (lesson && completedLesson(b)) complete.add(lesson)
  }
  return complete
}

export function nextLesson(b: Brief, games: Brief[]) {
  const current = exercise(b)
  if (!current || !completedLesson(b)) return
  const complete = courseProgress(games)
  complete.add(current)
  const missing = (e: Exercise) => !complete.has(e)
  return course.slice(course.indexOf(current) + 1).find(missing) ?? course.find(missing)
}
