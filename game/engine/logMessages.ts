import { cardName, english, joinMessages, msg, named, validMessageData, creditMessage, type Message } from './messages.ts'
import { cards } from '../catalog.ts'
import type { DamageType, Side } from '../types.ts'

export { cardName as card, english, joinMessages as join, msg, named as text, type Message }

export type LogPart = {
  kind: 'text' | 'card' | 'damage' | 'points' | 'credits' | 'clicks' | 'tags' | 'counter' | 'server'
  text: string
  id?: string
  face?: number
}
const kinds = ['damage', 'score', 'tags', 'run', 'ice', 'economy', 'result', 'other'] as const
export type LogEvent = {
  kind: typeof kinds[number]
  tagChange?: 'gain' | 'loss'
  side?: Side
  parts: LogPart[]
}
export type StructuredLog = Omit<LogEvent, 'parts'> & {
  raw: string
  message: Message
  turn?: number
}

// Resolve links only from the printed name this seat already received. Never
// use a card's present position, private handle or the other seat's view.
const names = new Map<string, LogPart>()
for (const card of Object.values(cards)) {
  names.set(card.title, { kind: 'card', text: card.title, id: card.id })
  card.faces.forEach(({ title }, i) =>
    names.set(title, { kind: 'card', text: title, id: card.id, face: i + 1 }),
  )
}
export const namedCard = (name: string) => names.get(name)

type Clause = Message | undefined | false
export function line(side: Side | undefined, kind: LogEvent['kind'], ...clauses: Clause[]): StructuredLog {
  const message = joinMessages(clauses.filter((c): c is Message => !!c), ' · ')
  return { kind, ...(side && { side }), message, raw: english(message) }
}
export const event = (...clauses: Clause[]) => line(undefined, 'other', ...clauses)
export const corp = (...clauses: Clause[]) => line('corp', 'other', ...clauses)
export const runner = (...clauses: Clause[]) => line('runner', 'other', ...clauses)
export const run = (...clauses: Clause[]) => line('runner', 'run', ...clauses)
export function source(title: string, ...clauses: Clause[]) {
  const id = namedCard(title)?.id
  const c = id && cards[id]
  return line(c ? c.side : undefined, c && c.type === 'ice' ? 'ice' : 'other', cardName(title), ...clauses)
}

// The original wire transcript uses lowercase seat names in some entries.
// Preserve that spelling for old clients, recordings and rule assertions.
export function lower(entry: StructuredLog): StructuredLog {
  return { ...entry, raw: entry.raw[0].toLowerCase() + entry.raw.slice(1) }
}
export function turn(n: number, side: Side): StructuredLog {
  return { ...line(side, 'other', msg('Turn {0}', n), msg(side === 'corp' ? 'Corp' : 'Runner')), turn: n, raw: 'Turn ' + n + ' · ' + side }
}
export const concede = (side: Side) => lower(line(side, 'result', msg(side === 'corp' ? 'Corp concedes' : 'Runner concedes')))
// Receipts also use amounts as complete clauses, outside a sentence slot.
export function amount(kind: 'credits' | 'points' | 'clicks' | 'counter', value: Message) {
  switch (kind) {
    case 'credits': return named('{credits}', { credits: value })
    case 'points': return named('{points}', { points: value })
    case 'clicks': return named('{clicks}', { clicks: value })
    case 'counter': return named('{counter}', { counter: value })
  }
}
export const list = (titles: string[], separator = ', ') => joinMessages(titles.map(cardName), separator)
export const server = (site: { id: string; label: string }) =>
  site.id.startsWith('remote') ? named('Server {n}', { n: Number(site.id.slice(6)) }) : msg(site.label)
export const credits = (n: number, stealth = false) => creditMessage(n, stealth ? 'stealth' : undefined)
export const clicks = (n: number) => named(n === 1 ? '{n} click' : '{n} clicks', { n })
export const tags = (n: number) => named(n === 1 ? '{n} tag' : '{n} tags', { n })
export const points = (n: number) => named(Math.abs(n) === 1 ? '{n} point' : '{n} points', { n })
export const damage = (n: number, type: DamageType) =>
  named(type === 'net' ? '{n} net damage' : type === 'meat' ? '{n} meat damage' : '{n} core damage', { n })
export function counter(n: number, type: 'power' | 'virus' | 'agenda' | 'advancement') {
  switch (type) {
    case 'power': return named(n === 1 ? '{n} power counter' : '{n} power counters', { n })
    case 'virus': return named(n === 1 ? '{n} virus counter' : '{n} virus counters', { n })
    case 'agenda': return named(n === 1 ? '{n} agenda counter' : '{n} agenda counters', { n })
    case 'advancement': return named(n === 1 ? '{n} advancement counter' : '{n} advancement counters', { n })
  }
}
export const gain = (side: Side, n: number) => named(side === 'corp'
  ? n > 0 ? 'Corp gains {credits}' : 'Corp loses {credits}'
  : n > 0 ? 'Runner gains {credits}' : 'Runner loses {credits}', { credits: credits(Math.abs(n)) })
export function changeClicks(side: Side, n: number, next = false) {
  const args = { clicks: clicks(Math.abs(n)) }
  if (next) return named(side === 'corp'
    ? n > 0 ? 'Corp gains {clicks} next turn' : 'Corp loses {clicks} next turn'
    : n > 0 ? 'Runner gains {clicks} next turn' : 'Runner loses {clicks} next turn', args)
  return named(side === 'corp'
    ? n > 0 ? 'Corp gains {clicks}' : 'Corp loses {clicks}'
    : n > 0 ? 'Runner gains {clicks}' : 'Runner loses {clicks}', args)
}

// External tapes cannot supply arbitrary link IDs or faces. Only the public
// name is carried over the wire, and the display resolves it from the catalog.
export function validLog(value: unknown, raw: string): value is StructuredLog {
  if (!value || typeof value !== 'object') return false
  const entry = value as StructuredLog
  if (entry.raw !== raw || !kinds.includes(entry.kind) ||
      (entry.side !== undefined && entry.side !== 'corp' && entry.side !== 'runner') ||
      (entry.tagChange !== undefined && entry.tagChange !== 'gain' && entry.tagChange !== 'loss')) return false
  if (entry.turn !== undefined && (!Number.isSafeInteger(entry.turn) || !entry.side || raw.toLowerCase() !== turn(entry.turn, entry.side).raw.toLowerCase())) return false
  if (Object.keys(entry).some(k => !['raw', 'kind', 'side', 'turn', 'tagChange', 'message'].includes(k)) ||
      !validMessageData(entry.message)) return false
  const rendered = english(entry.message)
  return rendered === raw || rendered[0]?.toLowerCase() + rendered.slice(1) === raw ||
    rendered.replace(/^Runner loses (\d+ tags?)$/, 'Runner removes $1')
      .replace(/^Spent (\d+) credits? from /, 'Spent $1 from ')
      .replace(/^Corp places (\d+) advancement counters? on /, 'Corp places $1 advancement on ')
      .replace(/^Turn (\d+) · (Corp|Runner)$/, line => line.slice(0, 1) + line.slice(1).toLowerCase()) === raw
}
