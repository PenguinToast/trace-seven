import { winLabels } from '../outcomes.ts'
import type { Face, Player, View } from '../types.ts'
import { playbackFields, type Board } from './playbackDelta.ts'

// A recording contains only public playback fields for this perspective.
function card({ selected, overadvanceBenefit, hosted, ...face }: Face): Face {
  return hosted ? { ...face, hosted: hosted.map(card) } : face
}

function player({ identityAbility, identity, hand, discard, scored, other, ...state }: Player) {
  return { ...state, identity: card(identity), hand: hand.map(card), discard: discard.map(card),
    scored: scored.map(card), other: other.map(card) }
}

function site({ root, ice, ...rest }: View['servers'][number]) {
  return { ...rest, root: root.map(card), ice: ice.map(card) }
}

export function playbackBoard(view: View) {
  const board: Board = {}
  for (const key of playbackFields) if (view[key] !== undefined) board[key] = view[key]
  board.corp = player(view.corp)
  board.runner = player(view.runner)
  board.rig = view.rig.map(card)
  board.servers = view.servers.map(site)
  if (view.focus) board.focus = card(view.focus)
  if (view.winCondition && view.reason === winLabels[view.winCondition]) delete board.reason
  return board as Pick<View, typeof playbackFields[number]>
}
