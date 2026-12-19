import { reply, ask, publish } from '../../effects.ts'
import { catalogKey, msg, type Message } from '../../messages.ts'
import type { Side } from '../../../types.ts'
import type { CardContext, Flow, Game, PickDetails, Piece } from '../../api.ts'

type Selection = Pick<PickDetails, 'purpose' | 'gain' | 'hint' | 'declineLabel'> & {
  side: Side
  prompt: Message
  pieces: Piece[]
  count: number
  verb: string
  focus?: Piece
  optional?: boolean
  minimum?: number
  distinctTitles?: boolean
  remainder?: string
}

// A submitted batch must stop at the next instruction, even if both effects
// offer identical choices. The token belongs to this invocation, not the save.
const groups = new WeakMap<object, NonNullable<PickDetails['group']>>()
export function pickGroup(data: object, commit: string, distinct?: boolean, remainder?: string, minimum?: number) {
  let group = groups.get(data)
  if (!group) {
    group = {
      ...(minimum ? { minimum } : {}),
      commit, commitMessage: msg(catalogKey(commit)),
      ...(distinct !== undefined && { distinct, remainder, remainderMessage: remainder ? msg(catalogKey(remainder)) : undefined }),
    }
    groups.set(data, group)
  }
  return group
}

// Nothing moves between picks. Rebuild the eligible pool from the rule and
// subtract the chosen copies (or all copies of the chosen titles).
export function selectCards<D extends { g: Game }, T>(
  id: string, build: (data: D) => Selection, finish: (data: NoInfer<D>, picked: Piece[]) => Flow<T>,
  purpose = 'select-cards',
) {
  type Targets = D & { picked: Piece[] }

  const chosen = reply(function* (data: Targets, next?: Piece): Flow<T> {
    if (!next) return yield* finish(data, data.picked)
    data.picked.push(next)
    return yield* selectNext(data)
  })

  function limit({ count, pieces, distinctTitles }: Selection) {
    return Math.min(count, distinctTitles ? new Set(pieces.map(p => p.id)).size : pieces.length)
  }

  const choose = ask({ card: id, choose: purpose }, (data: Targets) => {
    const selection = build(data)
    const { side, prompt, pieces, count, focus, optional = false, minimum = 0, distinctTitles = false, remainder, ...details } = selection
    const { g, picked } = data
    const remaining = pieces.filter(p => !picked.some(q => distinctTitles ? p.id === q.id : p === q))
    return g.pick(side, prompt, remaining, optional && picked.length >= minimum, focus, {
      ...details, group: pickGroup(data, details.verb, distinctTitles, remainder, optional ? minimum : undefined),
      progress: { limit: limit(selection), picked: picked.map(p => p.uid) },
    })
  }, chosen)

  function* selectNext(data: Targets): Flow<T> {
    if (data.picked.length >= limit(build(data))) return yield* finish(data, data.picked)
    return yield* choose(data)
  }

  return (data: D) => selectNext({ ...data, picked: [] })
}

type PileChoice = Pick<Selection, 'count' | 'optional' | 'hint'>
type Source = CardContext

export function trashFromHand<D extends Source>(id: string, options: (data: D) => PileChoice) {
  return selectCards(id, (data: D) => {
    const { g, p } = data
    const { count, optional, hint } = options(data)
    const side = p.owner
    const prompt = count === Infinity
      ? msg(side === 'corp' ? 'Trash any number of cards from HQ' : 'Trash any number of cards from your grip')
      : optional
        ? msg(side === 'corp' ? 'Trash up to {0} cards from HQ' : 'Trash up to {0} cards from your grip', count)
        : msg(side === 'corp' ? 'Trash {0} cards from HQ' : 'Trash {0} cards from your grip', count)
    return {
      side, count, optional, hint, focus: p, verb: 'Trash', purpose: 'trash', pieces: g[side].hand,
      prompt,
    }
  }, function* ({ g, p }, targets): Flow {
    publish({ kind: 'trashed', cards: targets })
    return yield* g.trashMany(targets, p.owner)
  }, 'trash-from-hand')
}

export function shuffleIntoRD<D extends Source>(id: string, zone: 'hand' | 'discard', options: (data: D) => PileChoice) {
  return selectCards(id, (data: D) => {
    const { count, optional, hint } = options(data)
    const pieces = data.g.corp[zone]
    const limit = Math.min(count, pieces.length)
    const prompt = zone === 'hand'
      ? optional ? msg('Shuffle up to {0} from HQ into R&D', limit) : msg('Shuffle {0} from HQ into R&D', limit)
      : optional ? msg('Shuffle up to {0} from Archives into R&D', limit) : msg('Shuffle {0} from Archives into R&D', limit)
    return { side: 'corp', count, optional, hint, prompt, pieces, focus: data.p, verb: 'Shuffle', purpose: 'recycle' }
  }, function* ({ g }, targets): Flow<Piece[]> {
    for (const t of targets) g.move(t, 'deck')
    return finishRecycle(g, zone, targets)
  }, 'recycle')
}

// Release 183 could save a selection after the first card had already
// moved. Only an existing interrupted decision can enter this rule.
type SequentialRecycle = Source & {
  zone: 'hand' | 'discard'; count: number; optional: boolean; targets: Piece[]
}

function* recycleNext(data: SequentialRecycle): Flow<Piece[]> {
  if (data.targets.length >= data.count) return finishRecycle(data.g, data.zone, data.targets)
  return yield* recyclePick(data)
}

const recyclePick = ask({ choose: 'recycle-card' }, ({ g, p, zone, optional }: SequentialRecycle) => {
  const prompt = zone === 'hand' ? msg('Shuffle a card from HQ into R&D?') : msg('Shuffle a card from Archives into R&D?')
  return g.pick('corp', prompt, g.corp[zone], optional, p, { purpose: 'recycle' })
},
  function* (data, next?: Piece): Flow<Piece[]> {
    if (!next) return finishRecycle(data.g, data.zone, data.targets)
    data.targets.push(next)
    data.g.move(next, 'deck')
    return yield* recycleNext(data)
  })

function finishRecycle(g: Game, zone: SequentialRecycle['zone'], targets: Piece[]) {
  g.shuffle('corp', { from: zone, count: targets.length })
  return targets
}
