import { breakCost } from '../engine/breakPlan.ts'
import { orderedFundingPlan } from '../engine/fundingPlan.ts'
import { cards } from '../catalog.ts'
import { cardName, creditMessage, opaque, joinMessages, msg } from '../engine/messages.ts'
import { moveMessage, playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import type { BoardPlan } from '../protocol.ts'
import { parseStop, pauseForKey, pauseSettings, timingMode, toggleFunding } from '../engine/timing.ts'
import { jsonEncoder, stableJSON } from '../stableJSON.ts'
import type { ArchivesPlan, Face, FundingPlan, MovePlan, View } from '../types.ts'
import { positionCopies } from './locations.ts'
import type { PuzzleArchivesPick, PuzzleBundle, PuzzleMove } from './types.ts'

export const withoutUIDs = jsonEncoder(key => key === 'uid')
export const withoutCopyIds = (record: PlaybackMove): PlaybackMove => JSON.parse(withoutUIDs(record))

// Pauses change which decisions the player will see. Record the desired
// state so editing an earlier step can't silently invert a toggle.
export function puzzlePause(view: View, key: string): PlaybackMove | undefined {
  const actor = view.side
  if (view.winner || view.decision !== actor) return
  if (key === 'cancel-order' && view.reaction?.queued?.length) return { kind: 'cancel-order', actor }
  const when = pauseForKey(key)
  if (when && (when !== 'program' || actor === 'runner'))
    return { kind: 'pause', actor, when, enabled: when === 'funding' ? toggleFunding(view).manualFunding : !view[pauseSettings[when].field] }
  const stop = parseStop(key, actor)
  if (stop && view.stops && !view.manualWindows && timingMode(view, stop.name) !== stop.mode)
    return { kind: 'timing', actor, window: stop.name, policy: stop.mode }
}

export function puzzlePayment(view: View, key: string, fundingPlan: FundingPlan) {
  const action = view.actions.find(a => a.key === key)
  const ordered = view.funding && orderedFundingPlan(view.funding, fundingPlan)
  if (!ordered?.length || !action || action.mode !== ordered[0].amount) return
  const plan: MovePlan = { fundingPlan: ordered }
  const record = playedMove(view, key, plan)
  return { action, plan, record, move: withoutCopyIds(record) }
}

// Several selections can share the first button. Show the full intent in
// the author's confirmation and log. The solver sees only executed moves.
export function replyOption(move: PuzzleMove, view: View, key: string, plan?: BoardPlan) {
  const b = move.bundle
  const record = plan ? playedMove(view, key, plan) : move
  const action = view.actions.find(a => a.key === key)
  const host = plan?.rigHost && action?.rigHosts?.find(h => h.uid === plan.rigHost)
  const parts = [moveMessage(record.kind === 'install' && host ? { ...record, credits: host.cost } : record)]
  const actor = 'runner'
  if (b && 'archives' in b) {
    parts.length = 0
    const namedCopy = ({ id, slot }: { id: string; slot: string }) =>
      joinMessages([cardName(cards[id]), msg('#{0}', opaque(slot.split('.').slice(1).join('.')))], ' ')
    for (const { source, target, tools, steal } of b.archives) {
      const tool = source && tools.find(t => t.slot === source.slot)
      parts.push(tool ? joinMessages([
        namedCopy(tool), msg(tool.action === 'host' ? 'Host' : 'Remove from game'),
        namedCopy(target), ...(tool.price ? [creditMessage(tool.price)] : []),
      ]) : msg(steal ? 'Steal {0}' : 'Access {0}', namedCopy(target)))
    }
  }
  if (b && 'runServer' in b) parts.push(moveMessage({ kind: 'run', actor, server: b.runServer }))
  if (b && 'iceHost' in b) {
    const [server, , position] = b.iceHost.slot.split('.')
    const target = { server, zone: 'ice' as const, position: Number(position) }
    parts.push(moveMessage({ kind: 'select', actor, purpose: 'hostOnIce', targets: [target] }))
  }
  if (b && 'rigHost' in b) {
    const name = moveMessage({ kind: 'select', actor, purpose: 'host', targets: [{ id: b.rigHost.id }] })
    parts.push(joinMessages([name, msg('#{0}', opaque(b.rigHost.slot.split('.').at(-1)!))], ' '))
  }
  if (b && 'gripBreak' in b) {
    const { cards, ice, subs } = b.gripBreak
    parts.push(moveMessage({ kind: 'select', actor, purpose: 'trash', targets: cards.map(c => ({ id: c.id })) }))
    if (ice && action?.gripBreak) parts.push(moveMessage({
      kind: 'break', actor, ice: { id: ice.id }, subroutines: subs, ...breakCost(action.gripBreak, subs.length),
    }))
  }
  return { key: stableJSON(move), move, caption: parts.length === 1 ? parts[0] : joinMessages(parts, ' → ') }
}

type Choice = { key: string; move: PuzzleMove }

// Store the public quote with portable slots. A scripted opponent must
// recheck even unselected tools before declining them on another board.
export function puzzleArchives(view: View, picks: ArchivesPlan): PuzzleArchivesPick[] | undefined {
  if (view.side !== 'runner' || !picks.length || new Set(picks.map(p => p.key)).size !== picks.length) return
  const copies = new Map(Array.from(positionCopies<Face>(view, c => c.hosted),
    ([slot, c]) => [c.uid, c.id ? { slot, id: c.id } : undefined]))
  const actions = new Map(view.actions.map(a => [a.key, a]))
  const result: PuzzleArchivesPick[] = []
  const used = new Set<string>()
  let cost = 0
  for (const pick of picks) {
    const a = actions.get(pick.key)
    const target = a?.card && copies.get(a.card)
    if (!target || !a?.archives || !/^archives\.\d+$/.test(target.slot)) return
    const row: PuzzleArchivesPick = { target, safe: a.archives.safe, tools: [] }
    if (a.archives.steal) row.steal = true
    for (const { uid, ...tool } of a.archives.tools) {
      const copy = copies.get(uid)
      if (!copy || copy.id !== tool.id) return
      row.tools.push({ ...tool, slot: copy.slot })
      if (pick.source === uid) {
        if (used.has(uid)) return
        used.add(uid)
        // As on the board, a quoted use may have alternative funding.
        // Don't assume those credits can fund a second use as well.
        if (cost && tool.price && cost + tool.price > view.runner.credits + (view.run?.credits ?? 0)) return
        cost += tool.price
        row.source = copy
      }
    }
    if (pick.source !== undefined && !row.source) return
    row.tools.sort((a, b) => a.slot < b.slot ? -1 : a.slot > b.slot ? 1 : 0)
    result.push(row)
  }
  return result
}

// Attach the board selection to the exact button in the current offer.
// Both the solver and the opponent use this path.
export function puzzleSelection(view: View, key: string, plan: BoardPlan, options: Choice[]): PuzzleMove | undefined {
  if (plan.fundingPlan) return puzzlePayment(view, key, plan.fundingPlan)?.move
  const first = options.find(o => o.key === key)
  if (!first) return
  if (plan.archives) {
    if (plan.archives.quote !== view.archivesQuote || plan.archives.picks[0]?.key !== key) return
    const archives = puzzleArchives(view, plan.archives.picks)
    return archives && { ...first.move, bundle: { archives } }
  }
  const bundle = puzzleBundle(view, plan, options)
  return bundle && { ...first.move, bundle }
}

// Never store a wire key or a game-specific UID in an authored selection.
function puzzleBundle(view: View, plan: BoardPlan, options: Choice[]): PuzzleBundle | undefined {
  if (plan.orderKeys || plan.pickKeys) {
    const choices = new Map(options.map(o => [o.key, o.move]))
    const moves = (plan.orderKeys ?? plan.pickKeys!).map(k => choices.get(k))
    if (!moves.every(m => m !== undefined) || moves.some(m => m.bundle || m.resumeTiming)) return
    return plan.orderKeys ? { orderKeys: moves } : { pickKeys: moves }
  }
  if (plan.reviewPrograms === true) return { reviewPrograms: true }
  if (plan.runServer) return { runServer: plan.runServer }
  const positions = positionCopies<Face>(view, c => c.hosted)
  if (plan.iceHost) {
    for (const [slot, c] of positions) if (c.uid === plan.iceHost)
      return { iceHost: c.id ? { slot, id: c.id } : { slot } }
    return
  }
  const copies = new Map(Array.from(positions, ([slot, c]) =>
    [c.uid, c.id ? { slot, id: c.id } : undefined]))
  if (plan.rigHost) {
    const rigHost = copies.get(plan.rigHost)
    return rigHost && { rigHost }
  }
  if (plan.gripBreak) {
    const { ice, subs, cards } = plan.gripBreak
    const selected = cards.map(uid => copies.get(uid))
    const target = ice && copies.get(ice)
    if (ice && !target || !selected.every(c => c !== undefined)) return
    return { gripBreak: { ...(target && { ice: target }), subs, cards: selected } }
  }
  if (plan.reviewPrograms) {
    const target = copies.get(plan.reviewPrograms)
    return target && { reviewPrograms: target }
  }
  if (plan.breakPlan) {
    const ice = copies.get(plan.breakPlan.ice)
    return ice && { breakPlan: { ice, subs: plan.breakPlan.subs } }
  }
  const selected = (plan.discards ?? plan.trashInstalled)?.map(uid => copies.get(uid))
  if (!selected || !selected.every(c => c !== undefined)) return
  return plan.discards ? { discards: selected } : { trashInstalled: selected }
}
