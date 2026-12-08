import { packBoard } from '../../engine/playback.ts'
import { captureEngine, restoreEngine } from '../../server/engineState.ts'
import type { Match } from '../../engine.ts'
import type { Match as SavedMatch } from '../../server/model.ts'

// Fixtures create boards directly, outside the match store. Supply the
// original deal metadata that the server would load alongside the position.
export function save(game: Match) {
  const frame = game.frame()
  const boards = {
    corp: packBoard(frame.corp), runner: packBoard(frame.runner),
    ...(frame.omni && { omni: packBoard(frame.omni) }),
    ...(frame.spectator && { spectator: packBoard(frame.spectator) }),
  }
  const { seed, lists } = game as unknown as { seed: string; lists: Record<string, Record<string, number>> }
  const metadata = {
    seed, room: 'fixture', spectators: game.spectators,
    seats: { corp: { deck: { cards: lists.corp } }, runner: { deck: { cards: lists.runner } } },
  } as SavedMatch
  const saved = JSON.stringify({ image: captureEngine(game, boards), boards, metadata })
  return () => {
    const { image, boards, metadata } = JSON.parse(saved)
    return restoreEngine(image, boards, metadata)
  }
}

export function reopen(game: Match) {
  return save(game)()
}
