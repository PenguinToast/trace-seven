// The service owns Match instances directly. Simulations can address them by ID.
import { cards, type Deck } from './catalog.ts'
import { supported } from './registry.ts'
import { Match } from './engine/match.ts'
import type { Side, MissionId } from './types.ts'
export { Match }

const matches = new Map<string, Match>()
export async function start(
  match: string,
  seed: string,
  corp: Deck,
  runner: Deck,
  history: { side: Side; key: string }[] = [],
  mission?: MissionId,
) {
  const game = new Match(seed, corp, runner, mission)
  for (const { side, key } of history) game.apply(side, key)
  matches.set(match, game)
  return game.frame()
}
export async function act(match: string, side: Side, key: string) {
  const game = matches.get(match)
  if (!game) throw Error('Match is not loaded')
  game.apply(side, key)
  return game.frame()
}
export async function release(match: string) {
  matches.delete(match)
}
export function shutdown() {
  matches.clear()
}
export async function coverage() {
  return { count: supported.size, missing: Object.keys(cards).filter((id) => !supported.has(id)), notes: {} }
}
