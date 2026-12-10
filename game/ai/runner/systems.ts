import { backupCards, centralCredits, expressCredits, perimeterCredits, probeCredits, systems, type System } from '../../heist/systems.ts'
import { systemId } from '../../heist/physical.ts'
import type { Server, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, remote } from '../shared.ts'

export const dangerousAssets = new Set([
  'drago_ivanov', 'magistrate_revontulet', 'clearinghouse', 'hostile_architecture', 'phat_gioan_baotixita',
])

// Price the threat that is actually active, using only its public text
// and the board. With match point in reach, reserve cash for that run.
export function upgradeValue(v: View, source: string) {
  const key = v.heist?.systems?.corp.find(k => systemId(k, 'upgrade') === source)
  if (!key) return
  const race = v.runner.points >= v.runner.goal - 2
  const firstRemote = v.servers.find(s => s.id === 'remote1')
  switch (key) {
    case 'backup': return v.runner.hand.length < 3 || v.heist?.plan === 'damage' ? 8 : 4
    case 'voltage': return 8
    case 'perimeter': return 8
    case 'express': return firstRemote?.root.length ? 8 : 4
    case 'salvage': return v.servers.filter(s => remote(s) && s.root.length).length >= 2 ? 8 : 4
    case 'index':
    case 'haven':
    case 'capacitor':
    case 'crosslink':
    case 'afterimage':
    case 'switchboard':
    case 'slipstream':
    case 'workbench':
    case 'probe': return race || v.corp.credits >= 9 ? 2 : 5
  }
}

export function systemReady(v: View, key: System) {
  const systems = v.heist?.systems
  return !!systems?.runner.includes(key) && !systems.used.includes(key)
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
  if (remote(s) && s.ice.length && systemReady(v, 'perimeter'))
    reason = `Perimeter gives you ${perimeterCredits(s.ice.length)} run credit${s.ice.length === 1 ? '' : 's'} here.`
  if (replaces.has(via)) return { bonus, income, reason }
  if (s.id === 'archives' && systemReady(v, 'crosslink')) {
    income++
    bonus += s.ice.length ? 3 : 6.5
    reason = 'Breach Archives to recover a click and gain a credit from Crosslink.'
  }
  if (v.heist?.systems?.repeatTargets?.includes(s.id)) {
    income += 2
    if ((s.id === 'rd' ? c.deck : c.hand.length) > 1) bonus += 4.5
    reason = `Breach this server again for two more accesses from ${systems.afterimage.name}.`
  }
  const fromHQ = 1 + extra + Number(has(v.rig, 'docklands_pass'))
  if (s.id === 'hq' && systemReady(v, 'switchboard')) {
    income += centralCredits
    bonus += (c.hand.length > fromHQ ? 2 : 0) + (r.credits < 7 ? 2 : 0)
    reason = `Switchboard pays ${centralCredits} credits and adds an access on your first HQ breach this turn.`
  }
  if (s.id === 'rd' && systemReady(v, 'index')) {
    income += centralCredits
    bonus += (c.deck > 1 + extra ? 2 : 0) + (r.credits < 7 ? 2 : 0)
    reason = `Index pays ${centralCredits} credits and adds an access on your first R&D breach this turn.`
  }
  // Express can pay a steal or trash fee, but only after passing the ice.
  if (systemReady(v, 'express')) {
    const first = v.heist?.systems?.expressServer
    if (first && first !== s.id) {
      income += expressCredits
      // Finishing the pair can fund the next attack even on a small payout.
      bonus += r.credits < 8 ? 6 : 2
      reason = `Breach ${s.label} now to collect ${expressCredits} credits from Express.`
    } else if (!first && clicks > 0) {
      bonus += 3.5
      reason = (reason ? reason + ' ' : '') +
        `Breach ${s.label}, then a different server this turn for ${expressCredits} credits from Express.`
    }
  }
  return { bonus, income, reason }
}
