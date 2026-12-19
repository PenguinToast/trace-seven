import type { StatChange } from '../types.ts'
import { cardName, cardReference, cards, printedFace, type Card } from '../catalog.ts'
import { catalogKey, opaque, english, msg, named, type Message } from './messageFormat.ts'

export { activePrint, cardAlias, cardName, cardReference, type NamedCard, type CardTitle } from '../catalog.ts'
export { catalogKey, english, msg, named, opaque, type Message, type OpaqueString } from './messageFormat.ts'

export const signedValue = (amount: number) => opaque((amount > 0 ? '+' : '−') + Math.abs(amount))

// Reuse a slot from a projected message without dropping its card metadata
// or treating an existing string argument as a new translation key.
export function recordedSlot(message: Message, slot: string) {
  const value = message.args?.[slot]
  return typeof value === 'string' ? opaque(value) : value
}

// Reuse the printed face disclosed in the original event, even after a flip.
export function cardMention(message: Message | undefined, card: Card): Message | undefined {
  if (!message?.args) return
  if (message.key === '@card') {
    const { id, 0: title } = message.args
    if (id !== undefined ? id === card.id : title === card.title || card.faces.some(f => f.title === title)) return message
    return
  }
  for (const arg of Object.values(message.args)) {
    const found = typeof arg === 'object' && cardMention(arg, card)
    if (found) return found
  }
}

export function statSource({ cause, uid }: StatChange) {
  const sources = cause.kind === 'sources' ? cause.sources :
    cause.kind === 'card' || cause.kind === 'hidden' ? [cause] : []
  const via = sources.flatMap(source => {
    if (source.kind === 'hidden') return [msg('Card ability')]
    if (sources.length === 1 && uid && source.uid === uid) return []
    return [cardName(printedFace(cards[source.id], source.face))]
  })
  return via.length ? joinMessages(via, ' + ') : undefined
}

export function serverName(label: string) {
  return label.startsWith('Server ') ? named('Server {n}', { n: opaque(label.slice(7)) }) : msg(catalogKey(label))
}
export function serverSlot(server: Message, zone: 'ice' | 'root', position: number) {
  return joinMessages([server, msg(zone === 'ice' ? 'ice {0}' : 'root {0}', position)])
}
export function creditMessage(n: number, type?: 'stealth') {
  return named(type ? (n === 1 ? '{n} stealth credit' : '{n} stealth credits')
    : (n === 1 ? '{n} credit' : '{n} credits'), { n })
}
export function joinMessages(parts: readonly Message[], separator = ' · '): Message {
  return parts.length === 1 ? parts[0] : named('@join', { ...Object.fromEntries(parts.entries()), separator })
}

export function labeled(labelMessage: Message) { return { label: english(labelMessage), labelMessage } }
export function appendLabel(option: { label: string; labelMessage?: Message }, part: Message, separator = ' · ') {
  if (!option.labelMessage) throw Error('Missing action message')
  Object.assign(option, labeled(joinMessages([option.labelMessage, part], separator)))
}

// Read only the fields we understand. Message envelopes and named card
// metadata can grow. Template arguments and positional slots are exact:
// dropping one could change the caption, including which card it identifies.
// Return the input unchanged when it already satisfies the writer's schema.
export function readMessageData(value: unknown): Message | undefined {
  let remaining = 2048
  function read(value: unknown, depth: number): Message | undefined {
    if (!value || typeof value !== 'object' || Array.isArray(value) || depth > 24 || --remaining < 0) return
    const input = value as Message
    const { key, args } = input
    if (typeof key !== 'string') return
    const extra = Object.keys(input).some(k => k !== 'key' && k !== 'args')
    if (args === undefined) {
      if (!key.startsWith('@') && !/\{\w+\}/.test(key)) return extra ? { key } : input
      return
    }
    if (!args || typeof args !== 'object' || Array.isArray(args)) return
    let clean = args
    const keys = Object.keys(args)
    if (key === '@card') {
      if (typeof args[0] !== 'string' || (Object.hasOwn(args, 'id') ? !cardReference(input) : Object.hasOwn(args, 'face'))) return
      for (const k of keys) {
        if (k === '0' || k === 'id' || k === 'face') continue
        if (/^\d+$/.test(k)) return
        if (clean === args) clean = { ...args }
        delete clean[k]
      }
    } else if (key === '@legacy') {
      if (keys.length !== 1 || typeof args[0] !== 'string') return
    } else {
      const join = key === '@join'
      if (join) {
        if (typeof args.separator !== 'string' || args.separator.length > 16 ||
            !keys.filter(k => k !== 'separator').every((k, i) => k === String(i))) return
      } else {
        const slots = Array.from(key.matchAll(/\{(\w+)\}/g), m => m[1])
        if (key.startsWith('@') || slots.length !== keys.length || new Set(slots).size !== keys.length ||
            !slots.every(k => Object.hasOwn(args, k))) return
      }
      for (const k of keys) {
        const slot = args[k]
        if (join ? k === 'separator' : typeof slot === 'string' || Number.isFinite(slot)) continue
        const part = read(slot, depth + 1)
        if (!part) return
        if (part !== slot) {
          if (clean === args) clean = { ...args }
          clean[k] = part
        }
      }
    }
    return extra || clean !== args ? { key, args: clean } : input
  }
  return read(value, 0)
}

export function validMessageData(value: unknown): value is Message {
  return value !== undefined && readMessageData(value) === value
}

export function recordedMessage(value: unknown): Message {
  const message = readMessageData(value)
  if (!message) throw Error('Invalid recorded message')
  return message
}
