import { campaignId, isSkirmish, matchPageSize, replayExpired, type Brief } from '../protocol.ts'
import { completedLesson, exercise } from '../story/course.ts'

// Newest first. The archive is paged separately. The initial lobby also
// needs resumable tables and evidence of progress beyond the first page.
export function lobbyGames(games: Brief[]): Brief[] {
  const keep = new Set(games.slice(0, matchPageSize))
  const attempts = new Set<string>()
  const solves = new Set<string>()
  const chapters = new Set<number>()
  const completions = new Set<string>()
  const now = Date.now()

  // A reopened result refreshes this list, so one win or completion suffices.
  function completed(key: string, game: Brief) {
    if (completions.has(key)) return
    completions.add(key)
    keep.add(game)
  }

  for (const game of games) {
    if (!game.winner) keep.add(game)
    if (game.heist) {
      completed('heist', game)
      continue
    }
    if (game.puzzle) {
      if (!attempts.has(game.puzzle)) {
        attempts.add(game.puzzle)
        keep.add(game)
      }
      if (game.solved && !solves.has(game.puzzle)) {
        solves.add(game.puzzle)
        keep.add(game)
      }
      continue
    }
    if (!game.winner) continue
    // A favorite Skirmish can be replayed even after a long stretch in other modes.
    if (isSkirmish(game) && !replayExpired(game, now)) completed('skirmish', game)
    if (game.room && !game.rematched && (game.rematch || game.opponent?.rematch) && !replayExpired(game, now))
      keep.add(game)
    if (game.winner === game.side) completed(game.side, game)
    const lesson = exercise(game)
    if (lesson && completedLesson(game)) completed(lesson.key, game)
    if (game.chapter && game.campaign === campaignId && game.runId && game.runId !== 'lessons' &&
        game.runId !== 'practice' && !chapters.has(game.chapter)) {
      chapters.add(game.chapter)
      keep.add(game)
    }
  }
  return games.filter(game => keep.has(game))
}
