import { decisionPrompt } from './prompts.ts'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { findCardCopy } from '../../decisionLabels.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Action, Face, View } from '../../types.ts'
import { corpShortcut } from './board.ts'
import { quickAbility } from './cardIntent.ts'

// A key authorizes one move. Only the rules can tell whether an offer in
// another decision belongs to the same installation and rules step.
export function sameOffer(a: Action, b: Action) {
  return a === b || (!!a.repeatKey && a.repeatKey === b.repeatKey && a.kind === b.kind && a.card === b.card)
}

// Advancing the opponent's presentation can never authorize a game move.
// Both Next and ordinary passes need a fresh receipt. Never queue them.
type Progress = 'explicit' | { kind: 'pass' | 'next'; scope: string; decision: string }
export type Tap = {
  x: number; y: number; at: number; repeat?: Action; sub?: string; progress?: Progress
  bounds?: Pick<DOMRectReadOnly, 'left' | 'right' | 'top' | 'bottom'>
}

const repeatInterval = 350
export function progressSpill(from: Progress | undefined, to: Progress | undefined, elapsed: number) {
  return elapsed < repeatInterval && (!from || !to || from === 'explicit' || to === 'explicit' ||
    from.kind !== to.kind || from.scope !== to.scope || from.decision === to.decision)
}

// Touch and remounted buttons can restart the browser's click count.
// Across receipts only a verified repeat may spend again. A local row
// may still toggle, but never become a paid break under the same finger.
export function spillsIntoAction(previous: Tap | undefined, next: Tap) {
  if (!previous || next.at - previous.at >= repeatInterval) return false
  const rect = previous.bounds
  const inButton = rect && next.x >= rect.left && next.x <= rect.right && next.y >= rect.top && next.y <= rect.bottom
  if (!inButton && Math.hypot(next.x - previous.x, next.y - previous.y) >= 12) return false
  if (previous.progress || next.progress)
    return progressSpill(previous.progress, next.progress, next.at - previous.at)
  if (next.sub !== undefined && next.sub === previous.sub) return false
  return !(next.repeat && previous.repeat && sameOffer(previous.repeat, next.repeat))
}

export type PressTarget = {
  decision: string; key?: string; sub?: string; action?: Action; progress?: Progress
  // A modal and its local buttons have no move keys.
  control?: HTMLElement
}

// A button kept mounted for layout or focus can receive pointerdown
// before a receipt and click afterwards. The DOM node is not a command.
export function retargeted(down: PressTarget, click: PressTarget, repeat?: Action) {
  if (down.sub !== click.sub || down.control !== click.control) return true
  if (down.progress || click.progress)
    return down.decision !== click.decision || down.key !== click.key || !sameJSON(down.progress, click.progress)
  if (down.decision === click.decision && down.key === click.key) return false
  return !(down.action && repeat && sameOffer(down.action, repeat))
}

// Only unambiguous board shortcuts can accept more presses while waiting.
// Even these must come back undoable and still direct before the next play.
export function canBuffer(v: View, a: Action) {
  if (v.decision !== v.side || a.secondary || a.playWarning || a.runTargets || a.replaces?.length) return false
  if (a.quickAbility?.repeat) return !!quickAbility(v, a)
  if (v.phase !== 'action' || v.active !== v.side) return false
  if (a.kind === 'advance') return corpShortcut(v.actions.filter(o => o.card === a.card && !o.secondary)) === a
  if (a.kind === 'ability') return !!a.singleClick && !!a.card && !v.actions.some(o => o.card === a.card && o !== a)
  return a.kind === 'credit' || a.kind === 'remove-tag'
}

function clicks(a: Action) {
  return a.clickCost ?? (a.kind === 'ability' && !a.singleClick ? 0 : 1)
}

export function repeatLimit(v: View, a: Action) {
  const cost = clicks(a)
  if (cost) return Math.floor(v[v.side].clicks / cost)
  const spend = a.quickAbility?.spend
  if (spend) {
    const balance = a.card ? activeCopy(v, a.card)?.counters?.[spend.type] : undefined
    if (balance !== undefined) return Math.floor(balance / spend.count)
  }
  // Paid abilities can use several credit sources. Bound the burst and
  // let the next offer determine whether another payment is possible.
  return 8
}

function sameWindow(from: Snapshot, to: Snapshot) {
  const { view: v, brief: b } = to
  const old = from.view
  return !to.rewind && !to.spectator && !v.winner && b.id === from.brief.id && b.branch === from.brief.branch &&
    b.revision === from.brief.revision + 1 && to.step === b.revision && to.lastDecisionBy === v.side &&
    v.decision === v.side && v.side === old.side && v.turn === old.turn && v.active === old.active &&
    v.phase === old.phase && v.window === old.window && v.focus?.uid === old.focus?.uid &&
    v.run?.server === old.run?.server && v.run?.ice === old.run?.ice && v.run?.position === old.run?.position
}

function activeCopy(v: View, uid: string) {
  const find = (roots: Face[]) => {
    for (const root of roots) {
      const f = findCardCopy(root, uid)
      if (f && f.hostedState !== 'held') return f
    }
  }
  const player = v[v.side]
  const own = find(v.rig) ?? find(player.scored) ?? findCardCopy(player.identity, uid)
  if (own) return own
  for (const server of v.servers) {
    const face = find(server.root) ?? find(server.ice)
    if (face) return face
  }
}

export function canInspectAfter(v: View, a: Action) {
  return a.kind === 'ability' && !!a.card && !a.trigger && !a.playWarning && !a.replaces?.length &&
    !a.runTargets && !a.breakQuote && !a.gripPump && !a.serverInstall && !a.cardPick &&
    !decisionPrompt(v) && v.phase !== 'choice' && v.decision === v.side
}

// Keeping an inspector visible never authorizes a second payment. Refresh
// even a spent card from this seat's projection so its disabled reason shows.
export function nextInspection(from: Snapshot, a: Action, to: Snapshot) {
  const v = to.view
  if (!a.card || !canInspectAfter(from.view, a) || !sameWindow(from, to) ||
      decisionPrompt(v) || v.funding || v.reaction || v.earlyChoice) return
  const face = activeCopy(v, a.card)
  return face?.id && face.id === activeCopy(from.view, a.card)?.id ? face : undefined
}

export function nextRepeat(from: Snapshot, action: Action, to: Snapshot) {
  const v = to.view
  if (!action.repeatKey || !to.undo || !sameWindow(from, to) ||
      v[v.side].clicks !== from.view[v.side].clicks - clicks(action)) return
  // Neither menu may be ambiguous, even when one of the matching controls
  // happens to be hidden or secondary.
  const unique = (view: View) => {
    const candidates = view.actions.filter(a => a.repeatKey === action.repeatKey)
    return candidates.length === 1 ? candidates[0] : undefined
  }
  if (unique(from.view) !== action) return
  const next = unique(v)
  return next && next.key !== action.key && sameOffer(action, next) && canBuffer(v, next) ? next : undefined
}
