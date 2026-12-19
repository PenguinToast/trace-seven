import { stableJSON } from '../stableJSON.ts'
import type { Action, Face, Side, View } from '../types.ts'
import { choiceValue, sourcePiece, type Decision, type Game, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { choiceView } from './persistentChoices.ts'
import { boardView, publicAction } from './projection.ts'
import { def } from './pieces.ts'
import { isRunSource, usedThisRun } from './runLimits.ts'

// A scored agenda no longer occupies its original server. Its score receipt
// describes that event. Live counters, limits and declarations still matter.
function comparableSource(g: Game, p: Piece, side: Side) {
  if (p.owner !== side || p.host) return false
  const scored = p.zone === 'scored' && p.faceup && g[side].scored.includes(p)
  if (scored && g.hosted(p).length) return false
  if (!scored) {
    if (p.zone !== 'installed') return false
    if (side === 'runner' ? !p.faceup || !g.rig.includes(p) :
      !p.rezzed || !g.servers.some(s => s.id === p.server && s.root.includes(p))) return false
  }
  return Object.keys(p.marks).every(k =>
    k === 'installFee' || k === 'fullCost' || k === 'notHQ' || (k === 'used' && p.marks.used < g.serial) ||
    (scored && (k === 'advanced' || k === 'lastAdvance' || k === 'excess' || k.startsWith('from:'))))
}

// Only public sources in the same location can share a button or skip an
// ordering decision. Never consult hand, deck or facedown identities.
export function interchangeableSources(
  g: Match, d: Decision, faceOf: (p: Piece) => Face, choices: View['choices'], actions?: Action[],
): View['interchangeable'] {
  const first = d.options[0]
  if ((!first?.trigger && d.phase !== 'access') || d.options.length < 2 ||
      (d.turnOrder && first.trigger === 'turnStart') || !g.groupSources(d.side)) return
  const groups = new Map<string, number[]>()
  for (const [i, o] of d.options.entries()) {
    if (!o.trigger && !o.accessUid) continue
    // Order identities include the matched target. Separate occurrences
    // in the same batch can have identical public descriptions.
    if (o.trigger && (o.trigger !== first.trigger || o[choiceValue] !== first[choiceValue])) return
    const source = o[sourcePiece]
    if (!source || (!source.faceup && !source.rezzed)) return
    const id = source.id
    const group = groups.get(id)
    if (group) group.push(i)
    else groups.set(id, [i])
  }
  const result: string[][] = []
  for (const indices of groups.values()) {
    if (indices.length < 2) continue
    const copies = new Set<string>()
    let signature: string | undefined
    for (const i of indices) {
      const option = d.options[i]
      const p = option[sourcePiece]!
      if (!comparableSource(g, p, d.side) ||
          copies.has(p.uid) || isRunSource(g, p) || usedThisRun(g, p) || g.run?.boosts[p.uid] ||
          g.run?.flags['noBreak' + p.uid] ||
          choices?.some(c => c.card === p.uid || c.source === p.uid)) break
      if (p === d.orderSubject) {
        const rule = def(p).declineRest
        if (!rule?.sameOnSelf || rule.timing !== option.trigger) break
      }
      const face = faceOf(p)
      if (face.hosted?.length || face.suppressed) break
      const { uid, installedThisTurn, ...status } = face
      const { key, accessUid, ...offer } = actions?.[i] ?? publicAction(g, option, '')
      // The order label names the specific copy. Keep the quoted effect,
      // cost and all statuses, including strength and ability limits.
      const effect = option.trigger ? { ...offer, card: undefined, label: undefined, labelMessage: undefined } : offer
      // On the Corp's turn Seamless Launch distinguishes a fresh install.
      const current = stableJSON([p.zone, p.zone === 'installed' && p.server, status, effect,
        g.active === 'corp' && installedThisTurn])
      if (signature !== undefined && current !== signature) break
      signature = current
      copies.add(uid)
    }
    if (copies.size === indices.length) result.push([...copies])
  }
  return result.length ? result : undefined
}

export function interchangeableOrder(g: Match, d: Decision): boolean {
  if (!g.groupSources(d.side) || d.options.length < 2 || !d.options.every(o => o.trigger)) return false
  for (let step = g.resolving; step; step = step.parent)
    if (step.owner === d.side && step.turnOrder?.queued.length) return false
  const active = g.activeCards()
  const { face } = boardView(g, d.side, active)
  const groups = interchangeableSources(g, d, face, choiceView(g, d.side, active))
  return groups?.[0].length === d.options.length
}
