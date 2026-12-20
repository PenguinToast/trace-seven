import { catalogKey, cardName, english, joinMessages, msg, named, validMessageData, recordedMessage, creditMessage, type NamedCard, type Message } from './messages.ts'
import { cards } from '../catalog.ts'
import type { CardAction, DamageType, EffectCause, Side } from '../types.ts'
import { validCardAction, validEffectCause } from './effectCause.ts'

export { cardName as card, english, joinMessages as join, msg, named as text, type Message }

export type LogPart = {
  kind: 'text' | 'card' | 'damage' | 'points' | 'credits' | 'clicks' | 'tags' | 'counter' | 'server' | 'repeats'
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
  cause?: EffectCause
  action?: CardAction
  // A later public note can share the caption of this viewer's earlier play.
  playAt?: number
}

// Unambiguous constructed titles and older records resolve by printed name.
// Never use a private handle, current board position or another seat's view.
const names = new Map<string, LogPart & { kind: 'card'; id: string }>()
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
export const plays = (side: Side, card: Message) =>
  named(side === 'corp' ? 'Corp plays {card}' : 'Runner plays {card}', { card })
export const trashed = (card: Message) => named('Trashed {card}', { card })
export function source(title: NamedCard, ...clauses: Clause[]) {
  const c = 'card' in title ? title.card : cards[title.id]
  return line(c ? c.side : undefined, c && c.type === 'ice' ? 'ice' : 'other', cardName(title), ...clauses)
}

// The original wire transcript uses lowercase seat names in some entries.
// Preserve that spelling for old clients, recordings and rule assertions.
export function lower(entry: StructuredLog): StructuredLog {
  return { ...entry, raw: lowercase(entry.raw) }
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
export const list = (titles: NamedCard[], separator = ', ') => joinMessages(titles.map(cardName), separator)
export const server = (site: { id: string; label: string }) =>
  site.id.startsWith('remote') ? named('Server {n}', { n: Number(site.id.slice(6)) }) : msg(catalogKey(site.label))
export const outermostPosition = (server: Message) => named('Runner moves to the outermost position of {server}', { server })
export const extraAccess = (n: number) => named(n === 1 ? 'Runner gains {n} extra access' : 'Runner gains {n} extra accesses', { n })
export const credits = (n: number, stealth = false) => creditMessage(n, stealth ? 'stealth' : undefined)
export const clicks = (n: number) => named(n === 1 ? '{n} click' : '{n} clicks', { n })
export const tags = (n: number) => named(n === 1 ? '{n} tag' : '{n} tags', { n })
export const points = (n: number) => named(Math.abs(n) === 1 ? '{n} point' : '{n} points', { n })
export const damage = (n: number, type: DamageType) =>
  named(type === 'net' ? '{n} net damage' : type === 'meat' ? '{n} meat damage' : '{n} core damage', { n })
export function counterBalance(target: NamedCard | undefined, type: Parameters<typeof counter>[1], amount: number, total: number) {
  const change = msg(amount > 0 ? '+{0}' : '−{0}', counter(Math.abs(amount), type))
  const balance = named('{counter} ({n} total)', { counter: change, n: total })
  return target ? source(target, balance) : event(msg('a facedown card'), balance)
}

export function counter(n: number, type: 'power' | 'virus' | 'agenda' | 'advancement' | 'badPub') {
  switch (type) {
    case 'power': return named(n === 1 ? '{n} power counter' : '{n} power counters', { n })
    case 'virus': return named(n === 1 ? '{n} virus counter' : '{n} virus counters', { n })
    case 'agenda': return named(n === 1 ? '{n} agenda counter' : '{n} agenda counters', { n })
    case 'badPub': return named(n === 1 ? '{n} bad publicity counter' : '{n} bad publicity counters', { n })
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

// Explicit public card references must match a catalog title and face.
export function validLog(value: unknown, raw: string): value is StructuredLog {
  if (!value || typeof value !== 'object') return false
  const entry = value as StructuredLog
  return entry.raw === raw && validFields(entry) && validMessageData(entry.message) && spelling(entry.message, raw) !== false
}

const logFields = new Set(['raw', 'kind', 'side', 'turn', 'tagChange', 'message', 'playAt', 'cause', 'action'])
function validFields(entry: StructuredLog) {
  if (typeof entry.raw !== 'string' || !kinds.includes(entry.kind) ||
      (entry.cause !== undefined && !validEffectCause(entry.cause)) ||
      (entry.action !== undefined && (!validCardAction(entry.action) ||
        (entry.cause?.kind === 'hidden' && entry.action.kind !== 'play'))) ||
      (entry.playAt !== undefined && (!Number.isSafeInteger(entry.playAt) || entry.playAt < 1)) ||
      (entry.side !== undefined && entry.side !== 'corp' && entry.side !== 'runner') ||
      (entry.tagChange !== undefined && entry.tagChange !== 'gain' && entry.tagChange !== 'loss')) return false
  if (entry.turn !== undefined && (!Number.isSafeInteger(entry.turn) || !entry.side ||
      entry.raw.toLowerCase() !== turn(entry.turn, entry.side).raw.toLowerCase())) return false
  return Object.keys(entry).every(k => logFields.has(k))
}

// A handful of transcript spellings predate the templates. Preserve which
// convention was used, so the original log can be regenerated losslessly.
function original(rendered: string) {
  return rendered.replace(/^Runner loses (\d+ tags?)$/, 'Runner removes $1')
    .replace(/^Spent (\d+) credits? from /, 'Spent $1 from ')
    .replace(/^Corp places (\d+) advancement counters? on /, 'Corp places $1 advancement on ')
    .replace(/^Turn (\d+) · (Corp|Runner)$/, line => line.slice(0, 1) + line.slice(1).toLowerCase())
}
const lowercase = (text: string) => text.slice(0, 1).toLowerCase() + text.slice(1)
type Spelling = 'lower' | 'original'
function spelling(message: Message, raw: string): Spelling | undefined | false {
  const rendered = english(message)
  if (rendered === raw) return undefined
  if (lowercase(rendered) === raw) return 'lower'
  return original(rendered) === raw ? 'original' : false
}

type RecordedLog = Omit<StructuredLog, 'raw'> & { variant?: Spelling }
export function compactLog(line: StructuredLog): RecordedLog {
  if (!validFields(line) || !validMessageData(line.message)) throw Error('Invalid recorded log')
  const { raw, ...entry } = line
  const variant = spelling(entry.message, raw)
  if (variant === false) throw Error('Inconsistent recorded log')
  return variant ? { ...entry, variant } : entry
}

// Keep the compact/expanded discriminants for validation. Unknown additions
// belong to the stored input and must not escape through a seat or a file.
export function readLogEntry<T extends StructuredLog | RecordedLog>(entry: T): T {
  const message = recordedMessage(entry.message)
  let clean = message === entry.message ? entry : { ...entry, message }
  for (const key of Object.keys(entry)) {
    if (key === 'variant' || logFields.has(key)) continue
    if (clean === entry) clean = { ...entry }
    Reflect.deleteProperty(clean, key)
  }
  return clean
}

export function restoreLog(value: unknown): StructuredLog {
  if (!value || typeof value !== 'object' || 'raw' in value) throw Error('Invalid recorded log')
  const { variant, ...entry } = readLogEntry(value as RecordedLog)
  const rendered = english(entry.message)
  const raw = variant === 'lower' ? lowercase(rendered) : variant === 'original' ? original(rendered) : rendered
  const result = { ...entry, raw }
  if (variant !== undefined && raw === rendered) throw Error('Invalid transcript spelling')
  if (!validFields(result)) throw Error('Invalid recorded log')
  return result
}
