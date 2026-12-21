import { packBoard } from '../../engine/playback.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { captureEngine, restoreEngine } from '../../engine/restore/engineState.ts'
import type { Match } from '../../engine.ts'
import type { RestoreContext } from '../../engine/restore/position.ts'

// Fixtures create boards directly, outside the match store. Supply the
// original deal metadata that the server would load alongside the position.
export function save(game: Match) {
  const frame = game.frame()
  const boards = {
    corp: packBoard(frame.corp), runner: packBoard(frame.runner),
    ...(frame.omni && { omni: packBoard(frame.omni) }),
    ...(frame.spectator && { spectator: packBoard(frame.spectator) }),
  }
  const { seed, lists } = game as unknown as Pick<RestoreContext, 'seed' | 'lists'>
  const metadata = { seed, lists, spectators: game.spectators, job: game.raid?.job }
  const saved = JSON.stringify({ image: captureEngine(game, boards), boards, metadata })
  return () => {
    const { image, boards, metadata } = JSON.parse(saved)
    // Cold reads validate every projected seat before restoring the
    // engine. Exercise that boundary even for fixtures built directly.
    for (const seat of Object.keys(boards))
      checkStoredBoard({ ...structuredClone(boards[seat]), actions: [] })
    return restoreEngine(image, boards, metadata)
  }
}

export function reopen(game: Match) {
  return save(game)()
}
