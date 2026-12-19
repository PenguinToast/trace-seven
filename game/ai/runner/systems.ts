import { cardName, joinMessages, msg, serverName, type Message } from '../../engine/messages.ts'
import { backupCards, centralCredits, expressCredits, perimeterCredits, probeCredits, systems, type System } from '../../heist/systems.ts'
import { systemId } from '../../heist/physical.ts'
import type { Server, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, remote } from '../shared.ts'

const hardware = (key: System) => cardName({ id: systemId(key, 'hardware'), title: systems[key].name })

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
  let bonus = 0, income = 0, reason: Message | undefined
  // A failed probe can't pay for the current access or prevent lethal damage.
  if (v.heist?.systems?.probe?.installed && systemReady(v, 'probe') && c.credits >= 3 &&
      via !== 'tread_lightly' && s.ice.some(f => !f.rezzed)) {
    bonus += 2
    reason = msg('Test this ice. If the Corp rezzes it and the run fails, {1} pays {0} credits and draws a card.', probeCredits, hardware('probe'))
  }
  if (remote(s) && s.ice.length && systemReady(v, 'perimeter')) {
    const credits = perimeterCredits(s.ice.length)
    reason = msg(credits === 1 ? '{1} gives you {0} run credit here.' : '{1} gives you {0} run credits here.', credits, hardware('perimeter'))
  }
  if (replaces.has(via)) return { bonus, income, reason }
  if (s.id === 'archives' && systemReady(v, 'crosslink')) {
    income++
    bonus += s.ice.length ? 3 : 6.5
    reason = msg('Breach Archives to recover a click and gain a credit from {0}.', hardware('crosslink'))
  }
  if (v.heist?.systems?.repeatTargets?.includes(s.id)) {
    income += 2
    if ((s.id === 'rd' ? c.deck : c.hand.length) > 1) bonus += 4.5
    reason = msg('Breach this server again for two more accesses from {0}.', hardware('afterimage'))
  }
  const fromHQ = 1 + extra + Number(has(v.rig, 'docklands_pass'))
  if (s.id === 'hq' && systemReady(v, 'switchboard')) {
    income += centralCredits
    bonus += (c.hand.length > fromHQ ? 2 : 0) + (r.credits < 7 ? 2 : 0)
    reason = msg('{1} pays {0} credits and adds an access on your first HQ breach this turn.', centralCredits, hardware('switchboard'))
  }
  if (s.id === 'rd' && systemReady(v, 'index')) {
    income += centralCredits
    bonus += (c.deck > 1 + extra ? 2 : 0) + (r.credits < 7 ? 2 : 0)
    reason = msg('{1} pays {0} credits and adds an access on your first R&D breach this turn.', centralCredits, hardware('index'))
  }
  // Express can pay a steal or trash fee, but only after passing the ice.
  if (systemReady(v, 'express')) {
    const first = v.heist?.systems?.expressServer
    if (first && first !== s.id) {
      income += expressCredits
      // Finishing the pair can fund the next attack even on a small payout.
      bonus += r.credits < 8 ? 6 : 2
      reason = msg('Breach {0} now to collect {1} credits from {2}.', serverName(s.label), expressCredits, hardware('express'))
    } else if (!first && clicks > 0) {
      bonus += 3.5
      const express = msg('Breach {0}, then a different server this turn for {1} credits from {2}.',
        serverName(s.label), expressCredits, hardware('express'))
      reason = reason ? joinMessages([reason, express], ' ') : express
    }
  }
  return { bonus, income, reason }
}
