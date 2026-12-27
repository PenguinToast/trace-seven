// Independent board reader for audits of old puzzle files. The live editor
// sends the selection to Rust and never rebuilds a command from a View.
import type { PlaybackMove } from '../engine/playbackMove.ts'
import { parseStop, pauseForKey, pauseSettings, timingMode, toggleFunding } from '../engine/timing.ts'
import { jsonEncoder } from '../stableJSON.ts'
import type { ArchivesPlan, Face, View } from '../types.ts'
import { positionCopies } from './locations.ts'
import type { PuzzleArchivesPick } from './types.ts'

export const withoutUIDs = jsonEncoder(key => key === 'uid')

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
