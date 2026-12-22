import type { BoardEvent, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { animateRunStep } from './runUplink.ts'
import { animateSwitchback, switchbackTime } from './runSwitchback.ts'
import { animateRunOutcome } from './runOutcome.ts'
import { animateBridge, bridgeLaunch } from './runBridge.ts'
import { animateIntercept } from './runIntercept.ts'
import { encounterBranch } from './runRoute.ts'
import { animateBranch } from './runBranch.ts'
import { runMessage } from './boardChanges.ts'

// Approach lights follow the moving rail. An outcome can outlive that
// rail and a silent priority pass. Retire each at its own boundary.
export class RunMotion {
  private step?: () => void
  private outcome?: () => void
  private branch?: () => void

  clear() {
    this.step?.()
    this.outcome?.()
    this.branch?.()
    this.step = this.outcome = this.branch = undefined
  }

  // Decide where to pan before measuring the board. Start the actual
  // animations after the card and server positions have been recorded.
  prepare(before: View, view: View, events: BoardEvent[], { damage, scoring }: { damage: boolean; scoring: boolean }) {
    const runEvent = events.findLast(e =>
      e.kind === 'run' ? e.start || e.redirect || e.outcome : e.kind === 'successfulRun' && e.outcome)
    const start = runEvent?.kind === 'run' ? runEvent.start : undefined
    const outcome = runEvent && 'outcome' in runEvent ? runEvent.outcome : undefined
    const bridge = events.findLast(e => e === runEvent || (e.kind === 'run' && e.replacement))
    const replacement = bridge?.kind === 'run' ? bridge.replacement : undefined
    // A redirect can immediately reach the new server. Don't carry one
    // across the start of a second run, or infer one from ice changing sites.
    const route = outcome ? events.findLast(e => e.kind === 'run' && (e.start || e.redirect)) : runEvent
    const redirect = route?.kind === 'run' && route.redirect?.server === (outcome?.server ?? view.run?.server)
      ? route.redirect : undefined
    const moved = view.run?.server !== before.run?.server ||
      view.run?.traversal?.iceAhead !== before.run?.traversal?.iceAhead ||
      view.run?.traversal?.reached !== before.run?.traversal?.reached
    const bypassed = view.run?.traversal?.bypassed
    if (runEvent || moved || bypassed !== before.run?.traversal?.bypassed || view.run?.phase === 'run-end' || view.winner) {
      this.step?.()
      this.step = undefined
    }
    if (runEvent || replacement || view.winner || damage || scoring || view.turn !== before.turn ||
        (view.run && moved) || events.some(e => e.kind === 'play' || e.kind === 'install')) {
      this.outcome?.()
      this.outcome = undefined
    }

    const branch = !runEvent && !replacement && !scoring && !view.winner ? encounterBranch(before, view) : undefined
    // A just-passed ice can force a new encounter with the same copy.
    const follow = view.run?.ice !== before.run?.ice || moved || !!start || !!replacement?.target || !!branch
    if (this.branch && (follow || events.length || view.run?.phase !== before.run?.phase || view.winner)) {
      this.branch()
      this.branch = undefined
    }
    const show = (table: HTMLElement) => {
      // Enter with the real run, including a second run in the same move.
      // A remount, a redirect or a replay seek doesn't refresh the markers.
      if (start && !view.winner) {
        for (const el of table.querySelectorAll('.ability-notch[data-scope=run]')) el.animate([
          { transform: 'translateX(-10px) scaleX(.45)', opacity: 0 },
          { transform: 'translateX(2px) scaleX(1.08)', opacity: 1, offset: .6 },
          { transform: 'none' },
        ], { duration: duration(225), easing: 'ease-out', id: 'boardFeedback' })
      }
      // The grip can take damage and the run can end in the same step
      // (Diviner). Give the hit or redirect a head start on the marker.
      const showRoute = !view.winner && !scoring
      if (redirect && showRoute) {
        this.step = animateSwitchback(redirect, view.side, outcome?.kind === 'success' || !!view.run?.traversal?.reached)
      } else if (view.run?.traversal && view.run.phase !== 'run-end' && !view.winner && !outcome) {
        const launch = start?.server === view.run.server ? start : undefined
        const passed = moved && before.run?.server === view.run.server && before.run.traversal?.iceAhead === view.run.traversal.iceAhead + 1
        if (launch || (passed && bypassed)) this.step = animateRunStep(view.side, launch, bypassed)
        // A later stop or redirect in this same frame owns the rail. Never
        // suggest the Runner escaped it just because an earlier effect failed.
        else if (!runEvent && events.some(e => e.kind === 'prevent' && e.intercept)) {
          const site = table.querySelector('.site[data-site="' + CSS.escape(view.run.server) + '"]')
          this.step?.()
          if (site) this.step = animateIntercept(site, passed)
        } else if (branch) this.branch = animateBranch(table, branch)
      }
      const routeDelay = redirect ? switchbackTime : damage ? 190 : 0
      if (outcome && showRoute) {
        const caption = view.run?.replacement ? undefined : runMessage(outcome, before, view)
        this.outcome = animateRunOutcome(outcome, caption, view.side, routeDelay)
      }
      if (replacement && showRoute)
        return animateBridge(table, replacement, view.side, routeDelay + (outcome ? bridgeLaunch : 0))
    }
    return { follow, start, show }
  }
}
