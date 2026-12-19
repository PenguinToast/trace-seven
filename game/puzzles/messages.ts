import { cards } from '../catalog.ts'
import { clicks, counter, credits, tags } from '../engine/logMessages.ts'
import { opaque, cardName, joinMessages, msg, named, serverName, type Message } from '../engine/messages.ts'
import { serverLabel } from '../engine/state.ts'
import type { IntelFact, ZoneRange } from './intel.ts'
import type { Puzzle, PuzzleCounter } from './types.ts'

const site = (id: string) => serverName(serverLabel(id))
const copies = (card: Message, n: number) => n > 1 ? joinMessages([msg('{0}', n), card], ' × ') : card

export const puzzleTurnMessage = (turn: number) => turn === 0 ? msg('Opponent’s turn') : msg('Turn {0}', turn)

export function puzzleGoalMessage(p: Pick<Puzzle, 'side' | 'target'>): Message {
  const target = p.target
  switch (target.kind) {
    case 'points': return msg('Win on agenda points.')
    case 'flatline': return msg('Flatline the Runner.')
    case 'trash': {
      const n = target.count ?? 1
      if (target.card) {
        const card = cardName(cards[target.card])
        return n === 1 ? named('Trash an installed copy of {card}.', { card })
          : named('Trash {n} installed copies of {card}.', { n, card })
      }
      return n === 1 ? msg(p.side === 'runner' ? 'Trash an installed Corp card.' : 'Trash an installed Runner card.')
        : named(p.side === 'runner' ? 'Trash {n} installed Corp cards.' : 'Trash {n} installed Runner cards.', { n })
    }
    case 'score':
    case 'steal': {
      const score = target.kind === 'score'
      const n = target.count ?? 1
      const card = target.card && copies(cardName(cards[target.card]), n)
      if (target.server) {
        const server = site(target.server)
        if (card) return named(score ? 'Score {card} in {server}.' : 'Steal {card} from {server}.', { card, server })
        return n === 1 ? named(score ? 'Score an agenda in {server}.' : 'Steal an agenda from {server}.', { server })
          : named(score ? 'Score {n} agendas in {server}.' : 'Steal {n} agendas from {server}.', { n, server })
      }
      if (card) return named(score ? 'Score {card}.' : 'Steal {card}.', { card })
      return n === 1 ? msg(score ? 'Score an agenda.' : 'Steal an agenda.')
        : named(score ? 'Score {n} agendas.' : 'Steal {n} agendas.', { n })
    }
  }
}

function zoneLabel({ zone, server, hosts, start, count, whole }: ZoneRange, isCounter: boolean) {
  const name = zone === 'corpScored' || zone === 'runnerScored' ? msg('{0} score area', msg(zone === 'corpScored' ? 'Corp' : 'Runner'))
    : zone === 'corpRemoved' || zone === 'runnerRemoved' ? msg('{0} · Removed from game', msg(zone === 'corpRemoved' ? 'Corp' : 'Runner'))
    : zone === 'ice' || zone === 'root' ? msg(zone === 'ice' ? 'Ice protecting {0}' : 'Root of {0}', site(server!))
    : zone === 'grip' ? msg('Grip') : zone === 'stack' ? msg('Stack') : zone === 'heap' ? msg('Heap')
    : zone === 'rig' ? msg('Rig') : site(zone)
  const range = opaque('#' + start + (count > 1 ? '–' + (start + count - 1) : ''))
  if (hosts) {
    const path = hosts.map(({ position, id }, i) => {
      const location = joinMessages([i ? msg('Hosted') : name, msg('{0}', opaque('#' + position))], ' ')
      return id ? joinMessages([location, cardName(cards[id])]) : location
    })
    path.push(count ? joinMessages([msg('Hosted'), msg('{0}', range)], ' ') : msg('Hosted'))
    return joinMessages(path, ' → ')
  }
  if (whole) return name
  if (zone !== 'rd' && zone !== 'stack' && zone !== 'ice')
    return isCounter ? name : joinMessages([name, msg('Known cards')])
  if (start === 1 && count === 1 && zone !== 'ice') return named('Top of {server}', { server: name })
  return joinMessages([name, msg('{0}', range)], ' ')
}

function counters(kind: PuzzleCounter, n: number) {
  if (kind === 'badPub') return named(n === 1 ? '{n} bad publicity counter' : '{n} bad publicity counters', { n })
  if (kind === 'credit') return msg(n === 1 ? '{0} hosted credit' : '{0} hosted credits', n)
  return counter(n, kind)
}

const typeNames = {
  identity: 'Identity', event: 'Event', program: 'Program', hardware: 'Hardware', resource: 'Resource',
  ice: 'Ice', agenda: 'Agenda', asset: 'Asset', operation: 'Operation', upgrade: 'Upgrade',
} as const

type IntelRow = string | { label: Message; value: Message }
export function puzzleIntelRow(f: IntelFact): IntelRow {
  if (f.kind === 'note') return f.text
  if (f.kind === 'mark') return { label: msg('Marked server'), value: site(f.server) }
  if (f.kind === 'resource') return {
    label: msg(f.side === 'corp' ? 'Corp' : 'Runner'),
    value: { credits, clicks, tags }[f.resource](f.value),
  }
  let label = zoneLabel(f, f.kind === 'counter')
  if (f.zone === 'ice' && !f.hosts && !f.whole) label = joinMessages([label, msg('Innermost first')])
  if (f.kind === 'count') return { label, value: msg(f.count === 1 ? '{0} card' : '{0} cards', f.count) }
  if (f.kind === 'counter') return { label, value: joinMessages([cardName(cards[f.id]), counters(f.counter, f.value)]) }

  // Group adjacent copies only. Unordered facts were sorted before rendering,
  // while a deck can put the same card on either side of another card.
  const values = f.kind === 'cards' ? f.ids : f.types
  const unrezzed = f.kind === 'cards' ? f.unrezzed : undefined
  const entries: Message[] = []
  for (let i = 0; i < values.length;) {
    const id = values[i]
    let end = i + 1
    while (values[end] === id && unrezzed?.[end] === unrezzed?.[i]) end++
    const name = f.kind === 'cards' ? cardName(cards[id]) : msg(typeNames[id as keyof typeof typeNames])
    const entry = copies(name, end - i)
    entries.push(unrezzed?.[i] ? joinMessages([entry, msg('Unrezzed')]) : entry)
    i = end
  }
  const ordered = f.kind === 'cards' && f.ordered
  if (entries.length > 1) {
    if (f.hosts) {
      if (!ordered) label = joinMessages([label, msg('Order unknown')])
    } else if (f.zone === 'rd' || f.zone === 'stack') label = joinMessages([label, msg(ordered ? 'Top to bottom' : 'Order unknown')])
    else if (f.zone === 'ice' && (f.whole || !ordered))
      label = joinMessages([label, msg(ordered ? 'Innermost first' : 'Order unknown')])
  }
  return { label, value: joinMessages(entries, ordered ? ' → ' : ', ') }
}
