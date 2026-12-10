import { isDeepStrictEqual } from 'node:util'
import { decisionLabel } from '../decisionLabels.ts'
import { playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { jsonEncoder } from '../stableJSON.ts'
import type { Face, View } from '../types.ts'

// Match UIDs change with the puzzle seed. When the print alone can't
// distinguish two legal plays, use the copy's location in the solver's view.
function locations(v: View) {
  const at = new Map<string, string>()
  function zone(name: string, cards: Face[]) {
    cards.forEach((card, i) => {
      const slot = name + '.' + (i + 1)
      at.set(card.uid, slot)
      if (card.hosted) zone(slot + '.hosted', card.hosted)
    })
  }
  for (const s of v.servers) {
    zone(s.id + '.ice', s.ice)
    zone(s.id + '.root', s.root)
  }
  zone('rig', v.rig)
  zone('hq', v.corp.hand)
  zone('grip', v.runner.hand)
  zone('archives', v.corp.discard)
  zone('heap', v.runner.discard)
  for (const side of ['corp', 'runner'] as const) {
    zone(side + '.scored', v[side].scored)
    zone(side + '.other', v[side].other)
    zone(side + '.identity', [v[side].identity])
  }
  return at
}

type Mode = (key: string) => string | undefined
const withoutUIDs = jsonEncoder(key => key === 'uid')

// A puzzle stores the same facts as a replay, with portable card references.
// The actual tape retains the live UIDs for highlighting cards on the board.
export function puzzleOptions(view: View, mode?: Mode) {
  const counts = new Map<string, number>()
  const options = view.actions.map(action => {
    const record = playedMove(view, action.key, {}, view.side, mode?.(action.key))
    const json = withoutUIDs(record)
    counts.set(json, (counts.get(json) ?? 0) + 1)
    return { action, record, json }
  })
  let at: Map<string, string> | undefined
  return options.map(({ action, record, json }) => {
    if (counts.get(json)! > 1) {
      const slots = at ??= locations(view)
      json = JSON.stringify(record, (key, value) => key === 'uid' ? slots.get(value) : value)
    }
    const move: PlaybackMove = JSON.parse(json)
    return { action, record, move }
  })
}

export function puzzleChoice(view: View, step: PlaybackMove | undefined, where: string, mode?: Mode) {
  const options = puzzleOptions(view, mode)
  const matches = options.filter(o => isDeepStrictEqual(o.move, step))
  if (matches.length === 1) return matches[0]
  const problem = !step ? 'Incomplete solution' : matches.length ? 'Ambiguous move' : 'Unknown move'
  const choices = options.map(o => decisionLabel(view, o.action) + ' · ' + JSON.stringify(o.move))
  throw Error(where + ' · ' + problem + '. Choose from\n' + choices.join('\n'))
}
