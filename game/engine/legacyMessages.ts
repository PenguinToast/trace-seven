import { lampadesTrash } from './cards/vantage_point/text.ts'
import { cards } from '../catalog.ts'
import vocabulary from '../data/legacyMessages.json' with { type: 'json' }
import {
  choiceAsMessage, iceKinds, primaryIceSets, pumpCounters, stealthChanges, trashTypes, type ChoiceMessage,
} from './gameplayMessages.ts'
import { cardAlias, english, joinMessages, msg, named, validMessageData, type Message } from './messages.ts'

const titles = new Set<string>()
const exact = new Set<string>()
for (const card of Object.values(cards)) {
  titles.add(card.title)
  for (const line of card.text.split('\n'))
    if (line.startsWith('[subroutine]')) exact.add(line.slice('[subroutine]'.length).trim())
  for (const face of card.faces) titles.add(face.title)
}

// Decisions saved to existing tapes, plus condensed board badges, have
// only their canonical labels. Generate that vocabulary from the same
// domains as the engine. No substring or translated-text matching.
const choices = new Map<string, Message>()
function register(message: ChoiceMessage) {
  const value = choiceAsMessage(message)
  choices.set(english(value), value)
}
for (const type of iceKinds) {
  register({ kind: 'iceType', type, present: false })
  register({ kind: 'iceType', type, present: true })
}
for (const types of primaryIceSets) register({ kind: 'iceTypes', types })
for (const change of stealthChanges) register({ kind: 'stealth', change })
for (const type of pumpCounters) register({ kind: 'counterPump', type })
for (const type of trashTypes) register({ kind: 'noTarget', type })

// A placement can refer only to another card in HQ. Lampades uses the
// printed cost of an accessed card, including zero.
const costs = new Set<number>()
for (const card of Object.values(cards)) {
  if (card.side !== 'corp') continue
  for (const bottom of [true, false]) register({ kind: 'placement', bottom, card: card.title })
  if (card.cost !== null) costs.add(card.cost)
}
for (const cost of costs) {
  const { label, labelMessage, pickVerb, pickVerbMessage } = lampadesTrash(cost)
  choices.set(label, labelMessage)
  choices.set(pickVerb, pickVerbMessage)
}

export const recordedChoice = (label: string) => choices.get(label)

// Frozen pre-migration English captions and gameplay templates. Indexing
// source keys here keeps replay conversion independent of the active locale
// and avoids shipping a second language pack to parse old snapshots.
type Template = { key: string; slots: string[]; chunks: string[]; length: number }
const patterns = new Map<string, Template[]>()
for (const key of vocabulary) {
  const slots = Array.from(key.matchAll(/\{(\w+)\}/g), m => m[1])
  if (!slots.length) {
    exact.add(key)
    continue
  }
  const chunks = key.split(/\{\w+\}/)
  if (new Set(slots).size < slots.length || chunks.slice(1, -1).includes('')) continue
  const prefix = chunks[0][0] ?? ''
  if (!patterns.has(prefix)) patterns.set(prefix, [])
  patterns.get(prefix)!.push({ key, slots, chunks, length: chunks.join('').length })
}
for (const list of patterns.values()) list.sort((a, b) => b.length - a.length)

// Only match complete templates, most specific first. Bounded literal scans
// avoid backtracking across a long or malformed caption from a local file.
const namedSlot: Record<string, RegExp> = {
  n: /^-?\d+$/, clicks: / clicks?$/, credits: / credits?$/, counter: / counters?$/,
  tags: / tags?$/, server: /^(?:HQ|R&D|Archives|Server \d+|New remote)$/,
}

function captures(text: string, { chunks, slots }: Template) {
  if (!text.startsWith(chunks[0]) || !text.endsWith(chunks.at(-1)!)) return
  let at = chunks[0].length
  const values: string[] = []
  for (const [i, slot] of slots.entries()) {
    const next = chunks[i + 1]
    const end = i === slots.length - 1 ? text.length - next.length : text.indexOf(next, at + 1)
    const optional = i === slots.length - 1 && !next && /[.?!]$/.test(chunks[i])
    if (end < at || (end === at && !optional) || (/[a-z]$/i.test(chunks[i]) && /[a-z]/i.test(text[at]))) return
    const value = text.slice(at, end)
    const pattern = namedSlot[slot.replace(/\d+$/, '')]
    if (value.includes(' · ') || (pattern && !pattern.test(value))) return
    values.push(value)
    at = end + next.length
  }
  return values
}

function convert(text: string, depth: number): Message {
  const choice = recordedChoice(text)
  if (choice) return choice
  if (titles.has(text)) return cardAlias(text)
  if (exact.has(text)) return msg(text)
  if (depth >= 6 || text.length > 4096) return msg('@legacy', text)
  const numbered = /^#(\d+) (.+)$/.exec(text)
  if (numbered) return msg('#{0} {1}', numbered[1], convert(numbered[2], depth + 1))
  if (text.startsWith(' ')) return msg(' {0}', convert(text.slice(1), depth + 1))
  if (text.startsWith('↳ ')) return msg('↳ {0}', convert(text.slice(2), depth + 1))
  if (/^(?:[+−-]?\d+|X)₡$/.test(text)) return msg('{0}₡', text.slice(0, -1))
  if (text.startsWith('corp · ') || text.startsWith('runner · ')) {
    const at = text.indexOf(' · ')
    return joinMessages([msg(text.slice(0, at)), convert(text.slice(at + 3), depth + 1)])
  }
  if (text.includes(' → ')) {
    const parts = text.split(' → ')
    if (parts.length <= 16) return joinMessages(parts.map(part => convert(part, depth + 1)), ' → ')
  }
  if (text.includes(', ')) {
    // A title can contain its own comma (Daeg, First Net-Cat).
    const words = text.split(', '), list: Message[] = []
    for (let i = 0; i < words.length; i++) {
      const pair = words[i] + ', ' + words[i + 1]
      if (titles.has(pair)) {
        list.push(cardAlias(pair))
        i++
      } else if (titles.has(words[i])) list.push(cardAlias(words[i]))
      else break
      if (i === words.length - 1) return joinMessages(list, ', ')
    }
  }
  for (const prefix of [text[0], '']) {
    for (const template of patterns.get(prefix) ?? []) {
      const values = captures(text, template)
      if (!values) continue
      const args: NonNullable<Message['args']> = {}
      for (const [i, value] of values.entries())
        args[template.slots[i]] = /\p{L}/u.test(value) ? convert(value, depth + 1) : value
      return named(template.key, args)
    }
  }
  if (text.includes(' · ')) {
    const parts = text.split(' · ')
    if (parts.length <= 256) {
      const suffix = parts.slice(1).join(' · ')
      if (exact.has(suffix) || recordedChoice(suffix))
        return joinMessages([convert(parts[0], depth + 1), convert(suffix, depth + 1)])
      return joinMessages(parts.map(part => convert(part, depth + 1)))
    }
  }
  return msg('@legacy', text)
}

export function validMessage(value: unknown, source: string): value is Message {
  return validMessageData(value) && english(value) === source
}

export function legacyMessage(text: string): Message {
  const message = convert(text, 0)
  return validMessage(message, text) ? message : msg('@legacy', text)
}
