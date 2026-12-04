import { deflateSync } from 'node:zlib'
import type { Match } from './model.ts'
import { deal, decode, moveFrom, restoreGame, restoreOffer, type Step } from './recording.ts'
import { positionalMenu, recoverStop, sameBoard } from './legacyUpgrade.ts'
import { historicalInput } from './historicalInput.ts'
import { releaseNumber, version } from '../version.ts'

const currentDigest = /^2:[a-f0-9]{64}$/

// Writer IDs date the original offer, even when the underlying storage
// format is current. A different release SHA alone needs no migration.
export function needsRecoveryUpgrade(path: Step[]) {
  return path.some(step => {
    const { menu, digest, build } = decode(step)
    if (!menu || !digest || !currentDigest.test(digest) || !build) return true
    if (!step.rev) return false
    const move = moveFrom(step.key)
    return !move.input || !currentDigest.test(move.parentDigest ?? '')
  })
}

// The database caller supplies a complete retained branch in parent order
// and commits the replacements together after checking for concurrent play.
export async function upgradeRecoveryPath(m: Match, path: Step[], { checkWinner = false } = {}) {
  if (!path.length || path[0].rev !== 0 || path[0].parent !== -1 || path.at(-1)!.rev !== m.head ||
      path.slice(1).some((step, i) => step.parent !== path[i].rev || step.rev <= step.parent))
    throw Error('Incomplete recording ancestry')
  if ((m.rulesRelease ?? 0) > releaseNumber) throw Error('Recording comes from a newer release')

  let game = deal(m)
  const replacements = new Map<number, Step>()
  const moves = path.map(step => step.rev ? moveFrom(step.key) : undefined)
  const updated: Step[] = []
  let parent: ReturnType<typeof decode> | undefined
  for (const [i, step] of path.entries()) {
    const fail = (reason: string) => Error(reason + ' at revision ' + step.rev)
    const move = moves[i]
    const saved = decode(step)
    let { key, frame } = step
    let matchedButton = false
    if (move && parent) {
      try {
        if (step.side !== 'corp' && step.side !== 'runner') throw fail('Invalid seat')
        let input
        if (move.input) {
          input = historicalInput(saved.build ?? m.version, move.input, saved.frame)
          game.resume(step.side, input)
        } else {
          // Resolve the selected button through the original offer, even
          // when the current engine reissued or reordered the menu.
          const n = parent.frame[step.side].actions.findIndex(a => a.key === move.key)
          const j = n < 0 ? -1 : game.menu().indexOf(parent.menu![n])
          if (n >= 0 && j < 0) throw fail('Retired choice')
          input = game.record(step.side, n < 0 ? move.key : game.wireKey(j))
          if (n < 0 && !('control' in input)) throw fail('Missing choice')
          matchedButton = true
          if (!sameBoard(m, game, saved.frame)) {
            const recovered = recoverStop(m, updated, step.side, input, saved.frame)
            game = recovered.game
            input = recovered.input
          }
        }
        if (input !== move.input || move.parentDigest !== parent.digest)
          key = JSON.stringify({ ...move, input, parentDigest: parent.digest })
      } catch {
        throw fail(matchedButton ? 'Original board differs' : 'Saved input cannot be reconstructed')
      }
    }
    const digest = game.recoveryDigest()
    // Validate both copies. The normal reader can skip inflating an ancestor
    // when the next input already carries its original digest.
    for (const evidence of [saved.digest, moves[i + 1]?.parentDigest]) {
      if (evidence !== undefined && evidence !== digest && !game.matchesDigest(evidence))
        throw fail('Original state digest differs')
    }
    const positional = !saved.menu || (moves[i + 1] !== undefined && !moves[i + 1]!.input)
    if ((!saved.digest || positional) && !matchedButton && !sameBoard(m, game, saved.frame))
      throw fail('Original board differs')
    if (!saved.menu || saved.digest !== digest || !saved.build) {
      // Keep the original views and writer stamp separate from the build
      // that reconstructed private state. Unstamped offers are always old.
      saved.menu ??= positionalMenu(game, saved.frame)
      saved.build ??= 'unversioned'
      saved.digest = digest
      frame = deflateSync(JSON.stringify({ ...saved, migratedBy: version }), { level: 6 })
    }
    // Every position may become the head after a rewind.
    try { restoreOffer(game, saved) } catch { throw fail('Original pending menu differs') }
    if (frame !== step.frame || key !== step.key) replacements.set(step.rev, { ...step, key, frame })
    updated.push(replacements.get(step.rev) ?? step)
    parent = saved
  }

  const byRev = new Map(updated.map(step => [step.rev, step]))
  const restored = await restoreGame({ ...m, version }, updated,
    async revisions => new Map(revisions.map(rev => [rev, byRev.get(rev)!])), { verifyAll: true })
  if (restored.recoveryDigest() !== parent?.digest || (checkWinner && restored.winner !== m.winner))
    throw Error('Converted recording did not round-trip')
  return replacements
}
