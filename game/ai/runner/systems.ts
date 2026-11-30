import { backupCards, expressCredits, perimeterCredits, probeCredits, type System } from '../../heist/systems.ts'
import type { Server, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, remote } from '../shared.ts'

export const dangerousAssets = new Set([
  'drago_ivanov', 'magistrate_revontulet', 'clearinghouse', 'hostile_architecture', 'phat_gioan_baotixita',
])

export function systemReady(v: View, key: System) {
  const h = v.heist
  return h?.job === 'hq' && h.systems?.runner.includes(key) && !h.systems.used.includes(key)
}

// Backup draws after collection but before steal and trash triggers. It
// cannot absorb damage from ice or an access ambush. Never count a card twice.
export function backupDraw(v: View, drawn = 0) {
  return systemReady(v, 'backup') ? Math.min(backupCards, v.runner.deck - drawn) : 0
}

// These two heist events replace a breach. Perimeter still funds the run.
const replaces = new Set(['pinhole_threading', 'chastushka'])

export function systemRun(x: Context, s: Server, via: string, extra: number, clicks: number) {
  const { v } = x
  const { corp: c, runner: r } = v
  let bonus = 0, income = 0, reason: string | undefined
  // A failed probe can't pay for the current access or prevent lethal damage.
  if (v.heist?.systems?.probe?.installed && systemReady(v, 'probe') && c.credits >= 3 &&
      via !== 'tread_lightly' && s.ice.some(f => !f.rezzed)) {
    bonus += 2
    reason = `Test this ice. If the Corp rezzes it and the run fails, Ghost Probe pays ${probeCredits} credits and draws a card.`
  }
  if (remote(s) && systemReady(v, 'perimeter'))
    reason = `Perimeter gives you ${perimeterCredits} credits to use during your first remote run this turn.`
  if (replaces.has(via)) return { bonus, income, reason }
  const fromHQ = 1 + extra + Number(has(v.rig, 'docklands_pass'))
  if (s.id === 'hq' && systemReady(v, 'switchboard') && c.hand.length > fromHQ) {
    bonus += 4
    reason = 'Switchboard adds an access to your first HQ breach this turn.'
  }
  if (s.id === 'rd' && systemReady(v, 'index') && c.deck > 1 + extra) {
    bonus += 4
    reason = 'Index adds an access to your first R&D breach this turn.'
  }
  // Express can pay a steal or trash fee, but only after passing the ice.
  if (systemReady(v, 'express')) {
    const first = v.heist?.systems?.expressServer
    if (first && first !== s.id) {
      income = expressCredits
      // Finishing the pair can fund the next attack even on a small payout.
      bonus += r.credits < 8 ? 6 : 2
      reason = `Breach ${s.label} now to collect ${income} credits from Express.`
    } else if (!first && clicks > 0) {
      bonus += 3.5
      reason = (reason ? reason + ' ' : '') +
        `Breach ${s.label}, then a different server this turn for ${expressCredits} credits from Express.`
    }
  }
  return { bonus, income, reason }
}
