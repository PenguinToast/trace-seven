import { cardReference } from '../catalog.ts'
import { english, msg, named, type Message } from './messageFormat.ts'

export { cardName, cardReference, type CardTitle } from '../catalog.ts'
export { english, msg, named, type Message } from './messageFormat.ts'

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
    if (key === '@card' && Object.hasOwn(args, 'id'))
      return keys.every(k => k === '0' || k === 'id' || k === 'face') && !!cardReference(value as Message)
    if (key === '@card' || key === '@legacy') return keys.length === 1 && typeof args[0] === 'string'
    if (key === '@join') return typeof args.separator === 'string' && args.separator.length <= 16 &&
      keys.filter(k => k !== 'separator').every((k, i) => k === String(i) && valid(args[k], depth + 1))
    const slots = Array.from(key.matchAll(/\{(\w+)\}/g), m => m[1])
    return !key.startsWith('@') && slots.length === keys.length && new Set(slots).size === keys.length &&
      slots.every(k => Object.hasOwn(args, k) && (typeof args[k] === 'string' || Number.isFinite(args[k]) || valid(args[k], depth + 1)))
  }
  return valid(value, 0)
}
