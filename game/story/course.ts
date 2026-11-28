import { retiredChapter, type Brief } from '../protocol.ts'
import type { Side } from '../types.ts'
import type { LessonKey } from './lessons.ts'

type Exercise = {
  key: LessonKey
  side: Side
  chapter?: number
  section?: string
  name: string
  learns: string
}

// Course order is independent of the saved lesson's seat, chapter and deal.
// Pair the same agenda and the same ice across the table before free play.
export const course: Exercise[] = [
  {
    section: 'The race for agendas',
    key: 'runnerIntro', side: 'runner', chapter: 1,
    name: 'Your first run',
    learns: 'Earn credits and steal Offworld Office from the Corp’s hand.',
  },
  {
    key: 'corpIntro', side: 'corp', chapter: 4,
    name: 'Protect an agenda',
    learns: 'Now Offworld Office is yours. Defend it behind ice and score it.',
  },
  {
    key: 'runnerTerms', side: 'runner', chapter: 2,
    name: 'Build your toolkit',
    learns: 'Read Conduit’s two abilities. Try both ways to run R&D and see how many cards you can access.',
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
    key: 'corpGame', side: 'corp',
    name: 'First Corp game',
    learns: 'Decide what to guard and when to score. Play a starter game to 6 points.',
  },
  {
    key: 'runnerGame', side: 'runner',
    name: 'First Runner game',
    learns: 'Read the Corp’s moves. Is the card behind the ice an agenda or a trap? Play to 6 points.',
  },
]

export const introduction = (side: Side) => course.find(e => e.side === side)!
export const lessonFor = (side: Side, chapter?: number) =>
  course.find(e => e.side === side && e.chapter === chapter)

export function exercise(b: Brief) {
  if (b.runId === 'lessons' && !retiredChapter(b)) return lessonFor(b.side, b.chapter)
}

export function pendingLesson(games: Brief[], side: Side, chapter?: number) {
  return games.find(b => !b.winner && b.side === side && b.chapter === chapter && exercise(b))
}

// The short exercises have objectives. In the last two games, learning
// to play through to a normal ending counts even if your opponent wins.
export function completedLesson(b: Brief) {
  return !!b.winner && (b.winner === b.side || (!b.chapter &&
    (b.reason === 'Agenda points' || b.reason === 'Flatline' || b.reason === 'R&D exhausted')))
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
