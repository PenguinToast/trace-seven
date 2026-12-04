import type { Match } from './model.ts'
import { deal, decode, encode, moveFrom, restoreGame, type Step } from './recording.ts'
import { legacyMatches } from './legacyRecording.ts'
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
export async function upgradeRecoveryPath(m: Match, path: Step[]) {
  if (!path.length || path[0].rev !== 0 || path[0].parent !== -1 || path.at(-1)!.rev !== m.head ||
      path.slice(1).some((step, i) => step.parent !== path[i].rev || step.rev <= step.parent))
    throw Error('Incomplete recording ancestry')
  if ((m.rulesRelease ?? 0) > releaseNumber) throw Error('Recording comes from a newer release')

  const game = deal(m)
  const replacements = new Map<number, Step>()
  const moves = path.map(step => step.rev ? moveFrom(step.key) : undefined)
  let parentDigest = ''
  for (const [i, step] of path.entries()) {
    const fail = (reason: string) => Error(reason + ' at revision ' + step.rev)
    const move = moves[i]
    const saved = decode(step)
    let key = step.key
    if (move) {
      try {
        const input = move.input ? historicalInput(saved.build ?? m.version, move.input, saved.frame) : game.record(step.side, move.key)
        if (move.input) game.resume(step.side, input)
        if (input !== move.input || move.parentDigest !== parentDigest)
          key = JSON.stringify({ ...move, input, parentDigest })
      } catch {
        throw fail('Saved input cannot be reconstructed')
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
    if (!saved.digest || positional) {
      // The legacy verifier omits a revoked spectator view for comparison.
      // The archival payload must retain every originally recorded view.
      if (!legacyMatches(game.frame(), { ...saved.frame }, positional, m.spectators))
        throw fail('Original board differs')
    }
    const menu = saved.menu ?? game.menu()
    const actions = saved.frame[game.actingSeat]?.actions
    if (!actions || saved.frame.corp.decision !== game.actingSeat ||
        actions.length !== menu.length || new Set(menu).size !== menu.length ||
        menu.some(id => typeof id !== 'string') || actions.some((a, j) => a.key !== game.wireKey(j)))
      throw fail('Original pending menu differs')
    if (moves[i + 1] && !moves[i + 1]!.input && saved.menu) {
      try { game.restoreMenu(saved.menu) } catch { throw fail('Original positional menu differs') }
    }
    let frame = step.frame
    if (!saved.menu || saved.digest !== digest || !saved.build) {
      // Pre-stamp writers recorded no build. Mark that provenance explicitly
      // so the live reader refreshes stale prompts under the installed rules.
      frame = encode(saved.frame, menu, digest, saved.build ?? 'unversioned')
    }
    if (frame !== step.frame || key !== step.key) replacements.set(step.rev, { ...step, key, frame })
    parentDigest = digest
  }

  const updated = path.map(step => replacements.get(step.rev) ?? step)
  const byRev = new Map(updated.map(step => [step.rev, step]))
  const restored = await restoreGame({ ...m, version }, updated,
    async revisions => new Map(revisions.map(rev => [rev, byRev.get(rev)!])), { verifyAll: true })
  if (restored.recoveryDigest() !== parentDigest) throw Error('Converted recording did not round-trip')
  return replacements
}
