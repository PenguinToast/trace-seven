import { serverName, type Message } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import { lockdowns } from '../../registry.ts'
import type { Face, View } from '../../types.ts'

export type ActiveLockdown = { face: Face; trigger: Message; warning: Message; servers: Set<string> }

// A resolving operation is public. Recompute its reach from the current
// projection so a moved piece of ice or a replay seek updates the warning.
export function activeLockdown(v: View): ActiveLockdown | undefined {
  for (const face of v.corp.other) {
    if (face.otherZone !== 'resolving' || !face.id || face.facedown || face.suppressed) continue
    const rule = lockdowns[face.id]
    if (!rule) continue
    const servers = new Set<string>()
    let trigger = rule.trigger
    if (rule.scope === 'chosen') {
      const choice = v.choices?.find(c => c.source === face.uid && c.id === face.id && c.server)
      const target = v.servers.find(s => s.id === choice?.server)
      if (target) {
        servers.add(target.id)
        trigger = { ...trigger, args: { 0: serverName(target.label) } }
      }
    } else if (rule.scope !== 'none') {
      for (const s of v.servers) {
        if (rule.scope === 'all' || s.ice.length) servers.add(s.id)
      }
    }
    return { face, trigger, warning: rule.warning, servers }
  }
}

// Playing a Current replaces either seat's previous one. A Lockdown
// can coexist with it. Only a resolving, public face belongs on the mat.
export function activeCurrent(v: View) {
  for (const side of ['corp', 'runner'] as const) {
    const face = v[side].other.find(f => f.otherZone === 'resolving' && !f.facedown && f.id &&
      cards[f.id]?.subtypes.includes('current'))
    if (face) return face
  }
}
