import { opaque, cardAlias, catalogKey, creditMessage, joinMessages, labeled, msg, named, type Message } from './messages.ts'

import type { CardPayment } from '../types.ts'

export function cardPaymentMessage(payment: CardPayment) {
  switch (payment.kind) {
    case 'trashSelf': return msg('Trash')
    case 'flipHostedCopy': return msg('flip one copy')
    case 'trashGrip': return payment.count === 1 ? msg('Trash a card from the grip') : msg('Trash {0} cards from your grip', payment.count)
  }
}

// Show the same consequence when starting a run and on its source ribbon.
export const programRunEffects = {
  baker: msg('At Archives, may pay 1 stealth ₡ to switch to HQ or R&D'),
  stargate: msg('Instead of breaching R&D, reveal 3 · Trash 1'),
}

const declineModes = ['skip-faceup', 'skip-encounter', 'skip-card', 'skip-window', 'skip-trashes'] as const
export type DeclineMode = typeof declineModes[number]
export function isDeclineRestMode(mode: unknown): mode is DeclineMode {
  return typeof mode === 'string' && declineModes.includes(mode as DeclineMode)
}
export function declineRestMessage(mode: DeclineMode, title: Message) {
  if (mode === 'skip-trashes') return msg('Skip {0} for these trashes', title)
  if (mode === 'skip-window') return msg('Skip {0} this time', title)
  if (mode === 'skip-card') return msg('Skip {0} for this card', title)
  return mode === 'skip-faceup'
    ? msg('Skip {0} on faceup discards this breach', title)
    : msg('Skip {0} this encounter', title)
}

// These domains also define the engine's menu order. Only public choices
// belong here. The private value used to resolve a decision stays on Option.
export const iceKinds = Object.freeze([
  'barrier', 'code gate', 'sentry', 'bioroid', 'ap', 'destroyer',
  'observer', 'harmonic', 'mythic', 'trap', 'tracer',
] as const)
// CR 2.16.6–7d. The first eleven remain the domain of older Pelangi
// decisions (and their plain-text playback reader).
export const iceKinds2026 = Object.freeze([
  ...iceKinds, 'advertisement', 'ambush', 'deep net', 'deflector', 'expendable',
  'grail', 'liability', 'morph', 'next', 'psi',
] as const)
export const subtypeName = (type: string) => msg(catalogKey(type === 'next' ? 'NEXT' : type))
export const primaryIceKinds = ['barrier', 'sentry', 'code gate'] as const
export const primaryIceSets = Array.from({ length: (1 << primaryIceKinds.length) - 1 },
  (_, i) => primaryIceKinds.filter((_, bit) => (1 + i) & (1 << bit)))
export const stealthChanges = [2, 3, -3, 5, 7] as const
export type StealthChange = typeof stealthChanges[number]
export const pumpCounters = ['power', 'virus'] as const
export type PumpCounter = typeof pumpCounters[number]
export const trashTypes = ['program', 'resource'] as const
export type TrashType = typeof trashTypes[number]
type IceKind = typeof iceKinds[number]
export type ChoiceMessage =
  | { kind: 'iceType'; type: typeof iceKinds2026[number]; present: boolean }
  | { kind: 'iceTypes'; types: readonly (typeof primaryIceKinds[number])[] }
  | { kind: 'stealth'; change: StealthChange }
  | { kind: 'counterPump'; type: PumpCounter; strengthGain?: number }
  | { kind: 'placement'; bottom: boolean; card: string }
  | { kind: 'noTarget'; type: TrashType }

// The same functions produce the English labels stored in historical
// decisions and the localized words displayed in each seat's browser.
export function choiceAsMessage(message: ChoiceMessage): Message {
  switch (message.kind) {
    case 'iceType': {
      const type = subtypeName(message.type)
      return message.present ? msg('{0} · already present', type) : type
    }
    case 'iceTypes': return joinMessages(message.types.map(type => msg(type)), ' + ')
    case 'noTarget': return msg('Trash 1 installed {0} · No target', msg(message.type))
    case 'placement':
      return msg(message.bottom ? 'Bottom · below {0}' : 'Top · above {0}', cardAlias(message.card))
    case 'counterPump':
    case 'stealth': {
      const credits = message.kind === 'stealth' ? creditMessage(1, 'stealth')
        : named(message.type === 'power' ? '{n} power counter' : '{n} virus counter', { n: 1 })
      // Older recordings only had the two +2 counter abilities.
      const change = message.kind === 'counterPump' ? '+' + (message.strengthGain ?? 2)
        : (message.change < 0 ? '−' : '+') + Math.abs(message.change)
      return named('Spend {credits} for {change} strength', { credits, change: opaque(change) })
    }
  }
}

export function choiceLabel(message: ChoiceMessage) {
  return { message, ...labeled(choiceAsMessage(message)) }
}

// Canonical spelling in older match logs.
export function gainedTypes(card: string, types: readonly IceKind[], encounter: boolean) {
  return card + ' gains ' + types.join(', ') + (encounter ? ' this encounter' : '')
}
