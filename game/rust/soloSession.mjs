// Solo commands resolve when their own move commits. Wait for the live
// opponent to hand control back, finish, or pause at a visible checkpoint.
import { setTimeout as delay } from 'node:timers/promises'
import { session } from '../tests/server/testServer.ts'

export function soloSession(id) {
  const game = session(id)
  const watch = async player => {
    const deadline = Date.now() + 5000
    while (Date.now() < deadline) {
      const s = await game.watch(player)
      if (s.botError) throw Error(s.botError)
      if (s.view.decision === s.brief.side || s.opponentSteps === 'paused' || s.brief.winner) return s
      await delay(25)
    }
    throw Error('Opponent did not finish the step')
  }
  return { ...game, watch }
}
