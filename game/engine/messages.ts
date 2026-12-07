import { formatMessage } from './messageFormat.ts'

// Only public, already projected values belong here. Literal argument strings
// (including player names) are never interpreted as templates or translated.
export interface Message { key: string; args?: Record<string, Message | string | number> }
type Slot = Message | string | number

export function named(key: string, args: Record<string, Slot>): Message { return { key, args } }
export function msg(key: string, ...args: Slot[]): Message {
  return args.length ? named(key, Object.fromEntries(args.entries())) : { key }
}
export function cardName(title: string) { return msg('@card', title) }
export function mentionsCard(message: Message | undefined, title: string): boolean {
  if (!message?.args) return false
  if (message.key === '@card') return message.args[0] === title
  return Object.values(message.args).some(value => typeof value === 'object' && mentionsCard(value, title))
}
export function serverName(label: string) {
  return label.startsWith('Server ') ? named('Server {n}', { n: label.slice(7) }) : msg(label)
}
export function creditMessage(n: number, type?: 'stealth') {
  return named(type ? (n === 1 ? '{n} stealth credit' : '{n} stealth credits')
    : (n === 1 ? '{n} credit' : '{n} credits'), { n })
}
export function joinMessages(parts: readonly Message[], separator = ' · '): Message {
  return parts.length === 1 ? parts[0] : named('@join', { ...Object.fromEntries(parts.entries()), separator })
}

export function renderMessage(message: Message, lookup: (key: string) => string,
  card: (title: string) => string, legacy: (text: string) => string = String): string {
  const { key, args } = message
  if (key === '@card') return card(String(args![0]))
  if (key === '@legacy') return legacy(String(args![0]))
  if (!args) return lookup(key)
  const values: Record<string, string | number> = Object.create(null)
  for (const [name, slot] of Object.entries(args))
    values[name] = typeof slot === 'object' ? renderMessage(slot, lookup, card, legacy) : slot
  if (key === '@join') {
    const separator = String(values.separator)
    delete values.separator
    return Object.values(values).join(separator)
  }
  return formatMessage(lookup(key), values)
}
export function english(message: Message) { return renderMessage(message, String, String) }
export function labeled(labelMessage: Message) { return { label: english(labelMessage), labelMessage } }
export function appendLabel(option: { label: string; labelMessage?: Message }, part: Message, separator = ' · ') {
  if (!option.labelMessage) throw Error('Missing action message')
  Object.assign(option, labeled(joinMessages([option.labelMessage, part], separator)))
}

// Check imported data before recursion or interpolation. A slot may occur
// only as often as it does in the source, so nesting cannot amplify input.
export function validMessageData(value: unknown): value is Message {
  let remaining = 2048
  function valid(value: unknown, depth: number): value is Message {
    if (!value || typeof value !== 'object' || Array.isArray(value) || depth > 24 || --remaining < 0) return false
    const { key, args } = value as Message
    if (typeof key !== 'string' || Object.keys(value).some(k => k !== 'key' && k !== 'args')) return false
    if (args === undefined) return !key.startsWith('@') && !/\{\w+\}/.test(key)
    if (!args || typeof args !== 'object' || Array.isArray(args)) return false
    const keys = Object.keys(args)
    if (key === '@card' || key === '@legacy') return keys.length === 1 && typeof args[0] === 'string'
    if (key === '@join') return typeof args.separator === 'string' && args.separator.length <= 16 &&
      keys.filter(k => k !== 'separator').every((k, i) => k === String(i) && valid(args[k], depth + 1))
    const slots = Array.from(key.matchAll(/\{(\w+)\}/g), m => m[1])
    return !key.startsWith('@') && slots.length === keys.length && new Set(slots).size === keys.length &&
      slots.every(k => Object.hasOwn(args, k) && (typeof args[k] === 'string' || Number.isFinite(args[k]) || valid(args[k], depth + 1)))
  }
  return valid(value, 0)
}
