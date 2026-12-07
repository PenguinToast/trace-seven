import { after, follow } from '../../effects.ts'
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
  return yield* selectNext({ g, side, prompt, remaining: pieces, optional, focus, details, group, limit, picked: [] })
}

type Targets = {
  g: Game; side: Side; prompt: Message; remaining: Piece[]; optional: boolean; focus?: Piece
  details: PickDetails; group: NonNullable<PickDetails['group']>; limit: number; picked: Piece[]
}

function* selectNext(data: Targets): Flow<Piece[]> {
  const { g, side, prompt, remaining, optional, focus, details, group, limit, picked } = data
  if (picked.length >= limit) return picked
  const pick = g.pick(side, prompt, remaining, optional, focus, {
    ...details, group, progress: { limit, picked: picked.map(p => p.uid) },
  })
  return yield* follow(pick, targetChosen, data)
}

const targetChosen = after('selection', 'target-chosen', function* (data: Targets, next?: Piece): Flow<Piece[]> {
  if (!next) return data.picked
  data.picked.push(next)
  data.remaining = data.remaining.filter(p => data.group.distinct ? p.id !== next.id : p !== next)
  return yield* selectNext(data)
})

type PileChoice = Pick<Selection, 'optional' | 'hint'>

export function* trashFromHand(g: Game, source: Piece, count: number, options: PileChoice): Flow<Piece[]> {
  const side = source.owner
  const amount = count === Infinity ? msg('any number of') : options.optional ? msg('up to {0}', count) : count
  const prompt = msg('Trash {0} cards from {1}', amount, side === 'corp' ? msg('HQ') : msg('your grip'))
  return yield* follow(selectCards(g, side, prompt, g[side].hand, count, {
    ...options, focus: source, verb: 'Trash', purpose: 'trash',
  }), trashSelected, { g, side })
}

export function* shuffleIntoRD(
  g: Game, source: Piece, zone: 'hand' | 'discard', count: number, options: PileChoice = {},
): Flow<Piece[]> {
  const pile = g.corp[zone]
  // These two original effects moved a card before asking for the next
  // selection. A rewind to that question must recover the actual zones.
  if (g.replayRule === 'sequential-recycle' && (source.id === 'sprint' || source.id === 'spin_doctor')) {
    return yield* recycleNext({ g, source, zone, count, optional: !!options.optional, targets: [] })
  }
  const limit = Math.min(count, pile.length)
  const prompt = zone === 'hand'
    ? options.optional ? msg('Shuffle up to {0} from HQ into R&D', limit) : msg('Shuffle {0} from HQ into R&D', limit)
    : options.optional ? msg('Shuffle up to {0} from Archives into R&D', limit) : msg('Shuffle {0} from Archives into R&D', limit)
  return yield* follow(selectCards(g, 'corp', prompt, pile, count, {
    ...options, focus: source, verb: 'Shuffle', purpose: 'recycle',
  }), shuffleSelected, { g, zone })
}

type SequentialRecycle = {
  g: Game; source: Piece; zone: 'hand' | 'discard'; count: number; optional: boolean; targets: Piece[]
}

function* recycleNext(data: SequentialRecycle): Flow<Piece[]> {
  const { g, source, zone, count, optional, targets } = data
  if (targets.length >= count) return finishRecycle(data)
  const prompt = zone === 'hand' ? msg('Shuffle a card from HQ into R&D?') : msg('Shuffle a card from Archives into R&D?')
  const pick = g.pick('corp', prompt, g.corp[zone], optional, source, { purpose: 'recycle' })
  return yield* follow(pick, recycleCard, data)
}

const recycleCard = after('recycle', 'return-card', function* (data: SequentialRecycle, next?: Piece): Flow<Piece[]> {
  if (!next) return finishRecycle(data)
  data.targets.push(next)
  data.g.move(next, 'deck')
  return yield* recycleNext(data)
})

function finishRecycle({ g, zone, targets }: SequentialRecycle) {
  g.shuffle('corp', { from: zone, count: targets.length })
  return targets
}

const trashSelected = after('selection', 'trash-from-hand',
  function* ({ g, side }: { g: Game; side: Side }, targets: Piece[]): Flow<Piece[]> {
    return yield* follow(g.trashMany(targets, side), targetsTrashed, { targets })
  })

const shuffleSelected = after('recycle', 'shuffle-selected',
  function* ({ g, zone }: { g: Game; zone: 'discard' | 'hand' }, targets: Piece[]): Flow<Piece[]> {
    for (const t of targets) g.move(t, 'deck')
    g.shuffle('corp', { from: zone, count: targets.length })
    return targets
  })

const targetsTrashed = after('selection', 'trashed-from-hand',
  function* ({ targets }: { targets: Piece[] }): Flow<Piece[]> {
    return targets
  })
