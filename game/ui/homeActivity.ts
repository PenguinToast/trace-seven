import { guestExpired, isSkirmish, replayExpired, retiredChapter, type Brief } from '../protocol.ts'
import { course, courseProgress, pendingLesson } from '../story/course.ts'
import { isCurrentChapter, type Save } from './campaign/save.ts'

export const homeModes = ['practice', 'lobby', 'heist', 'camp', 'puzzles'] as const
export type HomeMode = typeof homeModes[number]

export function homeMode(game: Brief): HomeMode | undefined {
  if (game.room) return 'lobby'
  if (game.heist) return 'heist'
  if (game.puzzle) return 'puzzles'
  if (game.runId === 'lessons' || game.lesson) return
  if (game.chapter) return 'camp'
  if (isSkirmish(game)) return 'practice'
}

// The lobby is a mix of recent games, older open tables and evidence of
// progress. A live opponent takes priority over any number of solo saves.
export function homeActivity(archive: Brief[], save: Save, attempts: number, heist?: Brief) {
  const now = Date.now()
  const games = archive.filter(g => !guestExpired(g, now) && !retiredChapter(g)).sort((a, b) => b.at - a.at)
  const recent = games.find(g => homeMode(g))
  const active = games.filter(g => !g.winner && !g.heistAbandoned && !g.olderLessonDeal && (!g.heist || g.id === heist?.id))
  const online = active.find(g => g.room)
  const skirmish = games.find(g => isSkirmish(g) && !replayExpired(g, now))
  const campaign = save.phase === 'brief' ? active.find(g => isCurrentChapter(save, g)) : undefined
  const started = save.phase !== 'opening' || save.number !== 1 || save.line > 0
  const complete = courseProgress(games)
  const lesson = course.find(e => !complete.has(e))
  const learning = lesson && pendingLesson(games, lesson.key)
  const lastMode = recent ? homeMode(recent) : started ? 'camp' : attempts ? 'heist' : undefined
  return {
    lastMode, online, skirmish, campaign, started, lesson, learning, completed: complete.size,
    resume: online ?? active.find(g => !g.puzzle && g.runId !== 'lessons'),
    puzzles: games.filter(g => g.puzzle),
  }
}

export type Activity = ReturnType<typeof homeActivity>
