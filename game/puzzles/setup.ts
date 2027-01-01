import { cards, type Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import { hostRule } from './hosting.ts'
import { hostedCards, idOf, type Puzzle, type Slot } from './types.ts'

// A card belongs to its printed side even on the other player's host.
// Held cards consume inventory but do not count as installed.
export function tableInventory(p: Puzzle) {
  const inventory = { corp: [] as string[], runner: [] as string[], installed: 0 }
  function visit(slot: Slot, installed = true) {
    const id = idOf(slot)
    inventory[cards[id].side].push(id)
    if (installed) inventory.installed++
    const children = hostedCards(slot)
    if (children.length) {
      // An incomplete draft can still be counted while its placement
      // is being corrected. Only a known storage rule waives the limit.
      const attached = hostRule(slot)?.installed ?? true
      for (const child of children) visit(child, attached)
    }
  }
  for (const slot of p.rig ?? []) visit(slot)
  for (const s of p.servers ?? []) {
    for (const slot of s.root ?? []) visit(slot)
    for (const slot of s.ice ?? []) visit(slot)
  }
  return inventory
}

// Cards that remain in the position. These are trusted scenario inventories,
// never submitted, validated or offered as constructed decklists.
export function puzzleDecks(p: Puzzle): Record<Side, Deck> {
  const table = tableInventory(p)
  const inventory = (side: Side, extras: string[]): Deck => {
    const seat = p[side]
    const cards: Record<string, number> = {}
    for (const slot of [...(seat.hand ?? []), ...(seat.deck ?? []), ...(seat.discard ?? []), ...(seat.other ?? []), ...extras]) {
      const id = idOf(slot)
      cards[id] = (cards[id] ?? 0) + 1
    }
    return { side, identity: idOf(seat.identity), name: p.title, format: 'puzzle', cards }
  }
  return {
    corp: inventory('corp', [
      ...(p.corp.scored?.map(idOf) ?? []),
      ...(p.runner.scored?.map(idOf) ?? []),
      ...table.corp,
    ]),
    runner: inventory('runner', table.runner),
  }
}

export const puzzleSeed = (p: Puzzle) => 'puzzle/' + p.id
