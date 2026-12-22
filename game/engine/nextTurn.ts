import type { Side } from '../types.ts'
import type { Game } from './api.ts'
import { native } from './native.ts'
import { bag } from './state.ts'

// Preserve only history observed by the current deck lists. The previous
// counters still supply nextClicks after the turn's lockdown cards expire.
export function nextTurn(g: Game, side: Side): Record<string, number> {
  const prev = g.flags
  if (native) {
    const runner = side === 'runner'
    const memory = {
      score: runner && !prev.additionalRunnerTurns && !!prev.score && g.deckIncludes('runner', d => !!d.remembersScore),
      runnerTurn: !runner && !!(prev['install:resource'] || prev.stolenPoints) && g.deckIncludes('corp', d => !!d.remembersRunnerTurn),
      clickLoss: !runner && !!prev.firstRunClickLost && g.deckIncludes('corp', d => !!d.tracksRunClickLoss),
      runs: !runner && !!prev.runs && g.deckIncludes('corp', d => !!d.remembersRuns),
    }
    const flags = native<Record<string, number>>('turns', { side, prev, servers: g.servers.map(s => s.id), memory })
    return Object.assign(bag(), flags)
  }
  const flags = Object.assign(bag(), {
    lastSuccess: prev.success ?? 0,
    ...(prev.accessed && { lastAccess: 1 }),
    lastHQ: prev['success:hq'] ?? 0,
    lastSteal: prev.steal ?? 0,
    lastTrash: prev.runnerTrash ?? 0,
    ...(prev.trashedDuringAccess && { lastAccessTrash: 1 }),
  })
  if (side === 'runner') {
    if (prev.additionalRunnerTurns > 1) flags.additionalRunnerTurns = prev.additionalRunnerTurns - 1
    if (prev.additionalRunnerTurns ? prev.corpLastScore : prev.score && g.deckIncludes('runner', d => !!d.remembersScore))
      flags.corpLastScore = 1
  }
  // Penalties through the next Runner discard and until the next Runner
  // turn expire at opposite turn boundaries, independent of identity changes.
  if (side === 'runner' && prev.handSizePenalty) flags.handSizePenalty = prev.handSizePenalty
  if (side === 'corp' && prev.handSizePenaltyUntilRunnerTurn)
    flags.handSizePenaltyUntilRunnerTurn = prev.handSizePenaltyUntilRunnerTurn
  if (side === 'corp' && (prev['install:resource'] || prev.stolenPoints) && g.deckIncludes('corp', d => !!d.remembersRunnerTurn)) {
    flags.lastResources = prev['install:resource'] || 0
    flags.lastStolenPoints = prev.stolenPoints || 0
  }
  if (side === 'corp' && prev.firstRunClickLost && g.deckIncludes('corp', d => !!d.tracksRunClickLoss))
    flags.lastRunClickLost = 1
  if (side === 'corp' && prev.runs && g.deckIncludes('corp', d => !!d.remembersRuns)) {
    flags.lastRuns = prev.runs
    if (prev.neutralRuns) flags.lastNeutralRuns = prev.neutralRuns
  }
  if (side === 'runner') for (const key of Object.keys(prev))
    if (key.startsWith('blockSubtype:')) flags[key] = prev[key]
  for (const site of g.servers) flags['lastSuccess:' + site.id] = prev['success:' + site.id] || 0
  if (side === 'corp' && prev.cannotAdvanceNext) flags.cannotAdvance = 1
  return flags
}
