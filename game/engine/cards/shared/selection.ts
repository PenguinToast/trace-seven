import { msg, type Message } from '../../messages.ts'
import type { Side } from '../../../types.ts'
import type { Flow, Game, PickDetails, Piece } from '../../api.ts'

type Selection = Pick<PickDetails, 'purpose' | 'gain' | 'hint' | 'declineLabel'> & {
  verb: string
  focus?: Piece
  optional?: boolean
  distinctTitles?: boolean
  remainder?: string
}

// One instruction, one set of targets. Don't move cards or resolve payments
// between picks. A group belongs to this invocation, even in chained effects.
export function* selectCards(
  g: Game, side: Side, prompt: Message, pieces: Piece[], count: number,
  { focus, optional = false, distinctTitles = false, remainder, ...details }: Selection,
): Flow<Piece[]> {
  const group = {
    commit: details.verb, commitMessage: msg(details.verb), distinct: distinctTitles,
    remainder, remainderMessage: remainder ? msg(remainder) : undefined,
  }
  const limit = Math.min(count, distinctTitles ? new Set(pieces.map(p => p.id)).size : pieces.length)
  const picked: Piece[] = []
  let remaining = pieces
  while (picked.length < limit) {
    const next = yield* g.pick(side, prompt, remaining, optional, focus, {
      ...details, group, progress: { limit, picked: picked.map(p => p.uid) },
    })
    if (!next) break
    picked.push(next)
    remaining = remaining.filter(p => distinctTitles ? p.id !== next.id : p !== next)
  }
  return picked
}

type PileChoice = Pick<Selection, 'optional' | 'hint'>

export function* trashFromHand(g: Game, source: Piece, count: number, options: PileChoice): Flow<Piece[]> {
  const side = source.owner
  const amount = count === Infinity ? msg('any number of') : options.optional ? msg('up to {0}', count) : count
  const prompt = msg('Trash {0} cards from {1}', amount, side === 'corp' ? msg('HQ') : msg('your grip'))
  const targets = yield* selectCards(g, side, prompt, g[side].hand, count, {
    ...options, focus: source, verb: 'Trash', purpose: 'trash',
  })
  yield* g.trashMany(targets, side)
  return targets
}

export function* shuffleIntoRD(
  g: Game, source: Piece, zone: 'hand' | 'discard', count: number, options: PileChoice = {},
): Flow<Piece[]> {
  const pile = g.corp[zone]
  // These two original effects moved a card before asking for the next
  // selection. A rewind to that question must recover the actual zones.
  if (g.replayRule === 'sequential-recycle' && (source.id === 'sprint' || source.id === 'spin_doctor')) {
    const targets: Piece[] = []
    const prompt = zone === 'hand' ? msg('Shuffle a card from HQ into R&D?') : msg('Shuffle a card from Archives into R&D?')
    for (let n = 0; n < count; n++) {
      const card = yield* g.pick('corp', prompt, pile, !!options.optional, source, { purpose: 'recycle' })
      if (!card) break
      targets.push(card)
      g.move(card, 'deck')
    }
    g.shuffle('corp', { from: zone, count: targets.length })
    return targets
  }
  const limit = Math.min(count, pile.length)
  const prompt = zone === 'hand'
    ? options.optional ? msg('Shuffle up to {0} from HQ into R&D', limit) : msg('Shuffle {0} from HQ into R&D', limit)
    : options.optional ? msg('Shuffle up to {0} from Archives into R&D', limit) : msg('Shuffle {0} from Archives into R&D', limit)
  const targets = yield* selectCards(g, 'corp', prompt, pile, count, {
    ...options, focus: source, verb: 'Shuffle', purpose: 'recycle',
  })
  for (const t of targets) g.move(t, 'deck')
  g.shuffle('corp', { from: zone, count: targets.length })
  return targets
}
