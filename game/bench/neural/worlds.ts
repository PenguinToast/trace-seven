/** Offline rollout positions sampled exclusively from one player's observations. */
import type { Context } from '../../ai/context.ts'
import type { OpponentList } from '../../ai/opponent.ts'
import { branch, information, sample } from '../../ai/simulation/position.ts'
import { cards } from '../../catalog.ts'
import type { Match } from '../../engine.ts'
import { eventCursor } from '../../engine/eventWindow.ts'
import type { Side, View } from '../../types.ts'
import { stackMatches, type StackMemory } from './stackMemory.ts'

export type World = NonNullable<ReturnType<typeof sample>>

const projectedDisplay = new Set<keyof View>([
  'events', 'eventCount', 'log', 'logMessages', 'logCount', 'prompt', 'promptMessage',
  'pickHint', 'pickHintMessage', 'unavailable', 'nextUnavailable', 'prohibitedRuns',
])

// Take the board and legal actions from the seat projection, but always
// follow transfers and their causes in that seat's own typed transcript.
// Keep the unmodified projection available to frozen scripted opponents.
export function seatEvidence(game: Match, view: View): View {
  if (view.corp.deckOrder || view.runner.deckOrder || !view.decklist) throw Error('Expected a playing seat')
  const { eventCount, events } = game.transcript.eventWindow(view.side)
  if (eventCount === undefined || !Number.isSafeInteger(eventCount) || eventCount < events.length)
    throw Error('Invalid seat event window')
  // A spread would also evaluate any lazy presentation getters. Neither
  // player history nor a loop check should force those projections.
  const evidence: Partial<View> = { log: [], eventCount, events }
  function copy<K extends keyof View>(key: K) { evidence[key] = view[key] }
  for (const key of Object.keys(view) as (keyof View)[]) if (!projectedDisplay.has(key)) copy(key)
  return evidence as View
}

export function trainingBranch(x: Context, world: World, manualAction = false) {
  const start = branch(x, world, manualAction)
  if (!start) return
  const synthetic = seatEvidence(start.g, start.synthetic)
  // branch carries forward the root seat's known cards. Anchor those
  // disclosures to the new world's cursor without replaying its setup.
  if (world.info.evidence.registered && start.mem.revealed)
    start.mem.revealed.cursor = eventCursor(synthetic)
  return { ...start, synthetic }
}

function valid(list: OpponentList, side: Side) {
  return Object.entries(list).every(([id, n]) => cards[id]?.side === side &&
    cards[id].type !== 'identity' && Number.isSafeInteger(n) && n > 0 && n <= cards[id].copies)
}

// Each index denotes a single attempted draw. Skipping an inconsistent
// hypothesis preserves reproducibility across slices and candidate moves.
export function worlds(x: Context, opponent: OpponentList, count: number, offset = 0, stack?: StackMemory): World[] {
  if (!Number.isSafeInteger(count) || count < 0 || !Number.isSafeInteger(offset) || offset < 0 ||
      !Number.isSafeInteger(offset + count)) throw Error('Invalid simulation sample range')
  const v = x.v
  if (!count || !v.decklist || v.heist || v.mission || v.run || v.phase !== 'action' ||
      !valid(v.decklist, v.side) || !valid(opponent, v.side === 'corp' ? 'runner' : 'corp')) return []
  const guards = new Map<string, string>()
  for (const s of v.servers) for (const f of [...s.ice, ...s.root]) {
    const id = f.seenId ?? x.m.knownRoots?.[f.uid]
    if (!id) continue
    if (cards[id]?.side !== 'corp' || (f.id && f.id !== id)) return []
    guards.set(f.uid, id)
  }
  if (stack && !stackMatches(v, stack)) return []
  const info = information(x, { registered: opponent, guards, remote: x.agendaProbability, stack: stack?.top })
  if (!info) return []
  const result: World[] = []
  for (let i = offset; i < offset + count; i++) {
    const world = sample(x, info, i)
    if (world) result.push(world)
  }
  return result
}
