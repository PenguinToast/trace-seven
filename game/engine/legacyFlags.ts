import type { Game, Run } from './api.ts'
import { count } from './restore/positionSchema.ts'

// Read pre-migration positions at the ownership boundary. In particular,
// mutate shared installation marks in place and keep explicit zero values.
type Flags = Record<string, number>
function rename(flags: Record<string, unknown>, from: string, to: string) {
  if (flags[from] === undefined) return
  flags[to] ??= flags[from]
  delete flags[from]
}

export function upgradeHeistFlags(data: Record<string, unknown>) {
  rename(data, 'jeitinho', 'tracksCentralRuns')
}

export function upgradeInstallationMarks(marks: Flags) {
  rename(marks, 'jeevesTurn', 'actionRefundTurn')
  rename(marks, 'declinePatch', 'declinedTrashDiscount')
}

export function upgradeTurnFlags({ flags, runner }: Game) {
  if (flags.blackHat !== undefined) {
    flags['access:hq'] ??= flags.blackHat
    flags['access:rd'] ??= flags.blackHat
    delete flags.blackHat
  }
  rename(flags, 'snareDamage', 'pendingNetDamage')
  const marks = runner.identity.marks
  if (marks.sifr !== undefined) {
    flags.handSizePenaltyUntilRunnerTurn ??= marks.sifr
    delete marks.sifr
  }
  for (const key of Object.keys(marks)) {
    if (key.startsWith('burn:')) rename(marks, key, 'removeOnAccess:' + key.slice(5))
  }
}

export function upgradeRunFlags(run: Partial<Run>) {
  if (run.flags?.emp === undefined) return
  run.iceRezzesRemaining ??= count.read(run.flags.emp)
  delete run.flags.emp
}
