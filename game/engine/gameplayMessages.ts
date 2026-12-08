import { cardName, creditMessage, joinMessages, labeled, msg, named, renderMessage, type Message } from './messages.ts'
import { formatMessage, type Translate } from './messageFormat.ts'

// These domains also define the engine's menu order. Only public choices
// belong here. The private value used to resolve a decision stays on Option.
export const iceKinds = [
  'barrier', 'code gate', 'sentry', 'bioroid', 'ap', 'destroyer',
  'observer', 'harmonic', 'mythic', 'trap', 'tracer',
] as const
export const primaryIceKinds = ['barrier', 'sentry', 'code gate'] as const
export const primaryIceSets = Array.from({ length: (1 << primaryIceKinds.length) - 1 },
  (_, i) => primaryIceKinds.filter((_, bit) => (1 + i) & (1 << bit)))
export const stealthChanges = [2, 3, -3] as const
export type StealthChange = typeof stealthChanges[number]
export const pumpCounters = ['power', 'virus'] as const
export type PumpCounter = typeof pumpCounters[number]
export const trashTypes = ['program', 'resource'] as const
export type TrashType = typeof trashTypes[number]
type IceKind = typeof iceKinds[number]
export type ChoiceMessage =
  | { kind: 'iceType'; type: IceKind; present: boolean }
  | { kind: 'iceTypes'; types: readonly (typeof primaryIceKinds[number])[] }
  | { kind: 'stealth'; change: StealthChange }
  | { kind: 'counterPump'; type: PumpCounter }
  | { kind: 'placement'; bottom: boolean; card: string }
  | { kind: 'noTarget'; type: TrashType }

// The same functions produce the English labels stored in historical
// decisions and the localized words displayed in each seat's browser.
export function choiceAsMessage(message: ChoiceMessage): Message {
  switch (message.kind) {
    case 'iceType': {
      const type = msg(message.type)
      return message.present ? msg('{0} · already present', type) : type
    }
    case 'iceTypes': return joinMessages(message.types.map(type => msg(type)), ' + ')
    case 'noTarget': return msg('Trash 1 installed {0} · No target', msg(message.type))
    case 'placement':
      return msg(message.bottom ? 'Bottom · below {0}' : 'Top · above {0}', cardName(message.card))
    case 'counterPump':
    case 'stealth': {
      const credits = message.kind === 'stealth' ? creditMessage(1, 'stealth')
        : named(message.type === 'power' ? '{n} power counter' : '{n} virus counter', { n: 1 })
      const change = message.kind === 'counterPump' ? '+2'
        : (message.change < 0 ? '−' : '+') + Math.abs(message.change)
      return named('Spend {credits} for {change} strength', { credits, change })
    }
  }
}

export function choiceText(message: ChoiceMessage | Message, t: Translate = formatMessage, name?: (s: string) => string | undefined) {
  return renderMessage('key' in message ? message : choiceAsMessage(message), key => t(key), title => name?.(title) ?? title)
}

export function choiceLabel(message: ChoiceMessage) {
  return { message, ...labeled(choiceAsMessage(message)) }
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
