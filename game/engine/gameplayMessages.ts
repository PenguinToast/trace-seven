import { formatMessage, type Translate } from './messageFormat.ts'

// These domains also define the engine's menu order. Only public choices
// belong here. The private value used to resolve a decision stays on Option.
export const iceKinds = [
  'barrier', 'code gate', 'sentry', 'bioroid', 'ap', 'destroyer',
  'observer', 'harmonic', 'mythic', 'trap', 'tracer',
] as const
export const lycianKinds = ['barrier', 'sentry', 'code gate'] as const
export const lycianSets = Array.from({ length: (1 << lycianKinds.length) - 1 },
  (_, i) => lycianKinds.filter((_, bit) => (1 + i) & (1 << bit)))
export const stealthChanges = [2, 3, -3] as const
export type StealthChange = typeof stealthChanges[number]
export const pumpCounters = ['power', 'virus'] as const
export type PumpCounter = typeof pumpCounters[number]
export const trashTypes = ['program', 'resource'] as const
export type TrashType = typeof trashTypes[number]
type IceKind = typeof iceKinds[number]
export type ChoiceMessage =
  | { kind: 'iceType'; type: IceKind; present: boolean }
  | { kind: 'iceTypes'; types: readonly (typeof lycianKinds[number])[] }
  | { kind: 'stealth'; change: StealthChange }
  | { kind: 'counterPump'; type: PumpCounter }
  | { kind: 'placement'; bottom: boolean; card: string }
  | { kind: 'lampades'; cost: number; compact: boolean }
  | { kind: 'noTarget'; type: TrashType }

// The same functions produce the English labels stored in historical
// decisions and the localized words displayed in each seat's browser.
export function choiceText(message: ChoiceMessage, t: Translate = formatMessage, name?: (s: string) => string | undefined) {
  switch (message.kind) {
    case 'iceType': {
      const type = t(message.type)
      return message.present ? t('{0} · already present', { 0: type }) : type
    }
    case 'iceTypes': return message.types.map(type => t(type)).join(' + ')
    case 'noTarget': return t('Trash 1 installed {0} · No target', { 0: t(message.type) })
    case 'placement':
      return t(message.bottom ? 'Bottom · below {0}' : 'Top · above {0}', { 0: name?.(message.card) ?? message.card })
    case 'lampades': {
      const n = message.cost
      if (message.compact) return t('Trash · 1 power + {0}₡ stealth', { 0: n })
      const credits = t(n === 1 ? '{n} stealth credit' : '{n} stealth credits', { n })
      const counter = t('{n} power counter', { n: 1 })
      return t('Trash with {card}', { card: name?.('Lampades') ?? 'Lampades' }) + ' · ' +
        t('{counter} and {credits}', { counter, credits })
    }
    case 'counterPump': return strengthText(t('{n} ' + message.type + ' counter', { n: 1 }), '+2', t)
    case 'stealth': {
      const change = (message.change < 0 ? '−' : '+') + Math.abs(message.change)
      return strengthText(t('{n} stealth credit', { n: 1 }), change, t)
    }
  }
}

export function choiceLabel(message: ChoiceMessage) {
  return { message, label: choiceText(message) }
}

// Costs and public cards are links or highlighted spans in the match log.
// Keep each of those slots intact until the renderer places its own parts.
export function strengthText(cost: string, change: string, t: Translate) {
  return t('Spend {credits} for {change} strength', { credits: cost, change })
}

export function gainedTypes(card: string, types: readonly IceKind[], encounter: boolean, t: Translate = formatMessage) {
  const names = types.map(type => t(type)).join(', ')
  return t(encounter ? '{card} gains {types} this encounter' : '{card} gains {types}', { card, types: names })
}
