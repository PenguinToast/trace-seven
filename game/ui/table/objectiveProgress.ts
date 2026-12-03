import { breachRoutes } from '../../heist/timing.ts'
import { receiptRoute } from '../../story/setup.ts'
import type { View } from '../../types.ts'

export function raidRoute({ heist, winner }: View) {
  if (!heist || winner || heist.pushing || heist.project) return
  const stops = breachRoutes[heist.job]
  if (stops && heist.progress < stops.length) return stops
}

function objective(view: View) {
  const raid = raidRoute(view)
  if (raid) return { route: raid, index: view.heist!.progress, targets: view.heist!.targets }
  if (!view.winner && view.mission?.id === 'receipt')
    return { route: receiptRoute, index: view.mission.progress[0], targets: view.mission.targets }
}

// A new highlight alone isn't a handoff. Targets can also change when a
// remote disappears, a turn expires, or the Runner is offered a bonus.
export function objectiveAdvance(before: View, after: View) {
  const a = objective(before), b = objective(after)
  if (!a || !b || a.route !== b.route || b.index !== a.index + 1 ||
      b.targets.length !== 1 || b.targets[0] !== b.route[b.index]) return
  // Sluice can start at any remote. Follow a replacement breach when
  // known, and light just the destination if the origin is ambiguous.
  const breached = before.run?.replacement?.target ?? before.run?.server
  const from = a.targets.length === 1 ? a.targets[0] : breached && a.targets.includes(breached) ? breached : undefined
  return { from, to: b.targets[0] }
}
