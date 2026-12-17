/** Offline rollout positions sampled exclusively from one player's observations. */
import type { Context } from '../../ai/context.ts'
import type { OpponentList } from '../../ai/opponent.ts'
import { information, sample } from '../../ai/simulation/position.ts'
import { cards } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import type { StackMemory } from './stackMemory.ts'

export type World = NonNullable<ReturnType<typeof sample>>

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
  if (stack && (stack.side !== v.side || stack.size !== v.runner.deck || stack.at !== (v.logCount ?? -1))) return []
  const info = information(x, { registered: opponent, guards, remote: x.agendaProbability, stack: stack?.top })
  if (!info) return []
  const result: World[] = []
  for (let i = offset; i < offset + count; i++) {
    const world = sample(x, info, i)
    if (world) result.push(world)
  }
  return result
}
