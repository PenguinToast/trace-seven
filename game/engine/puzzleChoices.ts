import type { View } from '../types.ts'
import { positionCopies } from '../puzzles/locations.ts'
import type { Decision, Game, Piece } from './api.ts'
import { semanticId } from './choices.ts'

// Only the author/solution evaluator needs this mapping. Never attach raw
// option values or hidden deck positions to a View or serialize them. Seat
// masking and removal of queued plans preserve the runner board object.
const choices = new WeakMap<View['runner'], Map<string, string>>()

export function capturePuzzleChoices(g: Game, d: Decision, view: View) {
  const copies = positionCopies<Piece>({
    corp: g.corp, runner: g.runner, servers: g.servers, rig: g.rig.filter(card => !card.host),
  }, card => g.hosted(card))
  const slots = new Map([...copies].map(([at, card]) => [card.uid, at]))
  const menu = new Map<string, string>()
  view.actions.forEach((a, i) => {
    // Mode values can themselves contain a JSON tuple of targets. Replace
    // handles in that tuple as well, so editions with new seeds stay portable.
    const id = semanticId(d, d.options[i]).replace(/[\w-]{14}/g, uid => slots.get(uid) ?? uid)
    menu.set(a.key, id)
  })
  choices.set(view.runner, menu)
}

export function puzzleIdentity(view: View, key: string) {
  return choices.get(view.runner)?.get(key)
}
