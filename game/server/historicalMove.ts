import { publicChoice } from '../engine/choices.ts'
import { canBreak } from '../engine/breakPlan.ts'
import { namedCard } from '../engine/logMessages.ts'
import { english, validMessageData } from '../engine/messages.ts'
import { isPlaybackPreference, playedMove, validPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { replayCaption } from '../engine/promoteReplay.ts'
import type { Action, MovePlan, Side } from '../types.ts'
import { seatView } from './model.ts'
import type { Move, Recording } from './recording.ts'

type HistoricalStep = { rev: number; side: Side | null; key: string | null; label: string | null }

// A few old pickers projected a printed title without its catalog ID.
// Only the explicit card token on the actor's own option identifies a card.
function withCard(action: Action): Action {
  const token = action.labelMessage
  if (action.id || token?.key !== '@card' || token.args?.[0] !== action.label) return action
  const card = namedCard(action.label)
  return card?.id && !card.face ? { ...action, id: card.id } : action
}

function unique(values: string[]) {
  return Array.isArray(values) && values.every(id => typeof id === 'string') && new Set(values).size === values.length
}

// A preference is a self-contained control, including when an old menu
// is unreadable. Reports and backfill must count exactly the same steps.
export function recordedPreference(move: Move) {
  const { key, input } = move
  return typeof key === 'string' && input && 'control' in input && input.control === key && Array.isArray(input.route) &&
    !('choice' in input) && isPlaybackPreference(key)
}

// Recovery identities may contain unrevealed targets. Use them only to
// locate the exact projected options in the recorded parent's menu.
function recover(previous: Recording, actor: Side, { key, input, parentDigest }: Move): PlaybackMove | undefined {
  if (!input || !Array.isArray(input.route) || typeof key !== 'string' ||
      (parentDigest !== undefined && parentDigest !== previous.digest)) return
  const view = seatView(previous.frame, actor)
  if ('control' in input) {
    if ('choice' in input || input.control !== key) return
    if (['concede', 'cancel-order', 'respond'].includes(key) ||
        key.startsWith('respond/')) return playedMove(view, key, {}, actor)
    return
  }
  const { menu } = previous
  const generation = /^\d+\./.exec(key)?.[0]
  if (view.decision !== actor || !generation || !menu || !unique(menu) || menu.length !== view.actions.length) return
  const byKey = new Map(view.actions.map(a => [a.key, a]))
  const offered = new Map<string, Action>()
  for (const [index, id] of menu.entries()) {
    const action = byKey.get(generation + index)
    if (!action) return
    offered.set(id, action)
  }
  const chosen = offered.get(input.choice)
  if (chosen?.key !== key) return
  const selected = withCard(chosen)
  const { picks, order, discards, trashInstalled, trashIce, breakPlan } = input
  if ([picks, order, discards, trashInstalled, trashIce, breakPlan, input.keepTurnPass, input.passOnApproach]
      .filter(value => value !== undefined).length > 1) return
  const plan: MovePlan = {}
  if (picks !== undefined || order !== undefined) {
    const ids = picks ?? order!
    if (!unique(ids) || ids[0] !== input.choice) return
    const group: Action[] = []
    const commit = view.pickGroup?.commit
    const purpose = commit === 'Trash' ? 'trash' : commit === 'Advance' ? 'advance' : undefined
    for (const id of ids) {
      const option = offered.get(id)
      if (!option) return
      const action = withCard(option)
      group.push(picks && purpose && !action.pickPurpose ? { ...action, pickPurpose: purpose } : action)
    }
    const keys = group.map(a => a.key)
    if (order) plan.orderKeys = keys
    else {
      const progress = view.pickProgress
      if (progress && keys.length > progress.limit - (progress.orderedPrints ?? progress.picked).length) return
      if (chosen.triggerIncome ? group.some(a => !a.triggerIncome || !a.card) :
        !view.pickGroup || group.some(a => (!a.cardPick && a.kind !== 'select') || (!a.id && !a.card))) return
      plan.pickKeys = keys
    }
    for (const action of group) byKey.set(action.key, action)
    return playedMove({ ...view, actions: [...byKey.values()] }, key, plan, actor, publicChoice(input.choice, actor))
  }
  if (discards !== undefined) {
    if (!unique(discards) || !discards.every(uid => view[actor].hand.some(f => f.uid === uid && f.id))) return
    plan.discards = discards
  }
  if (trashInstalled !== undefined || trashIce !== undefined) {
    const target = chosen.serverInstall
    const removed = trashInstalled ?? trashIce!
    if (!target || (trashIce !== undefined && target.zone !== 'ice') || !unique(removed)) return
    const zone = view.servers.find(s => s.id === target.server)?.[target.zone]
    if (!zone || !removed.every(uid => zone.some(f => f.uid === uid))) return
    plan.trashInstalled = removed
  }
  if (breakPlan !== undefined) {
    if (!chosen.breakQuote || chosen.breakQuote.ice !== breakPlan.ice ||
        !view.servers.some(s => s.ice.some(f => f.uid === breakPlan.ice)) ||
        !canBreak(chosen.breakQuote, breakPlan.subs)) return
    plan.breakPlan = breakPlan
  }
  if (selected === chosen) return playedMove(view, key, plan, actor, publicChoice(input.choice, actor))
  byKey.set(key, selected)
  return playedMove({ ...view, actions: [...byKey.values()] }, key, plan, actor, publicChoice(input.choice, actor))
}

// Only the pre-backfill reader and the one-time migration need the old
// menu. The caller must mask the resulting move before sending another
// seat's perspective, just as it would for a newly recorded move.
export function historicalMove(previous: Recording | undefined, row: HistoricalStep): PlaybackMove {
  if (!row.rev) return { kind: 'opening' }
  const actor = row.side
  if (actor !== 'corp' && actor !== 'runner') throw Error('Missing recorded actor')
  let move: Move | undefined
  try {
    if (row.key) move = JSON.parse(row.key)
    if (move && recordedPreference(move)) return { kind: 'preference', actor }
    if (move && previous) {
      const fact = recover(previous, actor, move)
      if (fact && validPlaybackMove(fact)) return fact
    }
  } catch { /* Retired inputs and incomplete plans can still have an authorized caption. */ }
  const saved = move?.labelMessage
  if (validMessageData(saved) && (row.label === null || row.label === english(saved)))
    return { kind: 'legacy', actor, message: replayCaption(english(saved), saved) }
  if (row.label) return { kind: 'legacy', actor, message: replayCaption(row.label) }
  return { kind: 'private', actor }
}
