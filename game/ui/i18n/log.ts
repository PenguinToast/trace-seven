import type { LocalizedTitle } from './slots.ts'
import { namedCard, type LogPart, type StructuredLog } from '../../engine/logMessages.ts'
import { cardReference, type Message } from '../../engine/messages.ts'
import { historicalCardCaption } from '../../engine/legacyCardCaptions.ts'
import type { Language } from './translator.ts'
import { amountSymbol } from './quantities.ts'
import type { GameSymbol } from '../symbols.ts'

type ProseKind = Exclude<LogPart['kind'], 'card'>
export type MessagePart = LogPart & ({ kind: 'card'; id: string; text: LocalizedTitle } | { kind: ProseKind }) & {
  server?: string
  symbol?: Pick<GameSymbol, 'icon' | 'amount' | 'unit'>
}

const emphasis = new Set<ProseKind>(['server', 'credits', 'clicks', 'counter', 'tags', 'damage', 'points'])

// Walk the translated template once. Inserted labels and nodes are opaque.
export function placeSlots(template: string, text: (part: string) => void, slot: (key: string) => void) {
  let start = 0
  for (const hit of template.matchAll(/\{(\w+)\}/g)) {
    if (start < hit.index) text(template.slice(start, hit.index))
    slot(hit[1])
    start = hit.index + hit[0].length
  }
  if (start < template.length) text(template.slice(start))
}

// Plain labels, board links and log entries use the same localized slot order.
// Keep disclosed references attached to their text. A literal argument never
// goes through name lookup, even if it matches a card in the chosen language.
export function messageParts(message: Message, lookup: (key: string, args?: Message['args']) => string,
  title: (ref: { id: string; face?: number }) => LocalizedTitle, name: (canonical: string) => LocalizedTitle | undefined,
  systems?: ReadonlyMap<string, string>): MessagePart[] {
  const parts: MessagePart[] = []
  function prose(text: string, kind: ProseKind) {
    if (!text) return
    const last = parts.at(-1)
    if (last?.kind === kind && !last.server && !last.symbol) last.text += text
    else parts.push({ kind, text })
  }
  function append(message: Message, kind: ProseKind) {
    // Structured recordings and resumed games can reach this renderer
    // without going through the legacy replay importer.
    message = historicalCardCaption(message) ?? message
    const { key, args } = message
    if (!args) {
      const text = lookup(key)
      if (key === 'HQ' || key === 'R&D' || key === 'Archives') parts.push({ kind: 'server', server: key, text })
      else prose(text, kind)
      return
    }
    if (key === '@legacy') return prose(String(args[0]), kind)
    if (key === '@card') {
      const text = String(args[0])
      const system = systems?.get(text)
      const ref = args.id !== undefined ? cardReference(message)
        : system ? { id: system, text } : namedCard(text)
      if (ref) {
        const part = { ...ref, kind: 'card' as const }
        parts.push({ ...part, text: title(part) })
      } else prose(name(text) ?? text, kind)
      return
    }
    if (key === '@join') {
      for (let i = 0; Object.hasOwn(args, i); i++) {
        if (i) prose(String(args.separator), kind)
        append(args[i] as Message, kind)
      }
      return
    }
    // The catalog has already checked that translations preserve every slot.
    if (key === '{0} repeat' || key === '{0} repeats') kind = 'repeats'
    const template = lookup(key, args)
    const quantity = amountSymbol(message)
    if (quantity) {
      const { slot, ...symbol } = quantity
      parts.push({ kind, symbol, text: template.replace('{' + slot + '}', symbol.amount) })
      return
    }
    if (key === 'Server {n}' && /^\d+$/.test(String(args.n))) {
      parts.push({ kind: 'server', server: 'Server ' + args.n, text: template.replace('{n}', String(args.n)) })
      return
    }
    placeSlots(template, text => prose(text, kind), field => {
      const slot = args[field]
      const role = field.replace(/\d+$/, '') as ProseKind
      const style = emphasis.has(role) ? role : kind
      if (typeof slot === 'object') append(slot, style)
      else prose(slot === undefined ? '{' + field + '}' : String(slot), style)
    })
  }
  append(message, 'text')
  return parts
}

export function displayLog(entry: StructuredLog, language: Pick<Language, 'parts'>,
  systems?: ReadonlyMap<string, string>) {
  return language.parts(entry.message, systems)
}
