import { cards, printedFace } from '../catalog.ts'
import { raidChoices } from '../heist/playback.ts'
import { printedMode } from './modeLabels.ts'
import { validCardPayment, type CardPayment } from '../types.ts'
import type { CounterCost, Side, View } from '../types.ts'
import { counter, credits } from './logMessages.ts'
import { cardPaymentMessage, choiceAsMessage, declineRestMessage, iceKinds2026, isDeclineRestMode, pumpCounters, stealthChanges, subtypeName } from './gameplayMessages.ts'
import { cardMention, cardName, english, joinMessages, msg, named, recordedMessage, serverSlot, validMessageData, type Message } from './messages.ts'
import { parseStop, pauses, pauseSettings, timingChoices, timingPolicies, type Policy, type TimingChoice } from './timing.ts'
import { serverZones } from './state.ts'
import { ReplayReadError } from './messageError.ts'

// The format describes the chosen play. All identifiers come from the
// acting seat's projection, never from a recovery option or its wire key.
// A face-down target can be identified by its public slot, not its print.
type CardRef = { id: string; uid?: string; face?: number } | { server: string; zone: typeof serverZones[number]; position: number } | { hidden: true }
type Guard<T = unknown> = (value: unknown) => value is T
type Fields = Record<string, Guard>
type Value<G> = G extends Guard<infer T> ? T : never
type Fact<F extends Fields> =
  { [K in keyof F as undefined extends Value<F[K]> ? never : K]: Value<F[K]> } &
  { [K in keyof F as undefined extends Value<F[K]> ? K : never]?: Value<F[K]> }

function oneOf<const T extends readonly string[]>(...values: T): Guard<T[number]> {
  return (x): x is T[number] => typeof x === 'string' && values.includes(x)
}
function optional<T>(guard: Guard<T>): Guard<T | undefined> {
  return (x): x is T | undefined => x === undefined || guard(x)
}
function list<T>(guard: Guard<T>): Guard<T[]> {
  return (x): x is T[] => Array.isArray(x) && x.length > 0 && x.length <= 512 && x.every(guard)
}
function exact(x: unknown, fields: Fields) {
  if (!x || typeof x !== 'object' || Array.isArray(x)) return false
  const row = x as Record<string, unknown>
  return Object.keys(row).every(k => Object.hasOwn(fields, k)) &&
    Object.entries(fields).every(([key, guard]) => guard(row[key]))
}
const count: Guard<number> = (x): x is number => typeof x === 'number' && Number.isSafeInteger(x) && x >= 0 && x <= 1_000_000
const uid: Guard<string> = (x): x is string => typeof x === 'string' && /^[a-zA-Z0-9_.-]{1,128}$/.test(x) && !(x in Object.prototype)
const print: Guard<string> = (x): x is string => typeof x === 'string' && Object.hasOwn(cards, x)
const server: Guard<string> = (x): x is string => typeof x === 'string' && /^(hq|rd|archives|remote[1-9]\d{0,5}|new)$/.test(x)
const references: Fields[] = [
  { id: print, uid: optional(uid), face: optional(count) },
  { server, zone: oneOf(...serverZones), position: count },
  { hidden: (flag): flag is true => flag === true },
]
const ref: Guard<CardRef> = (x): x is CardRef => {
  if (!references.some(fields => exact(x, fields))) return false
  const card = x as CardRef
  return !('id' in card) || card.face === undefined || !!cards[card.id].faces[card.face - 1]
}
const actor = oneOf('corp', 'runner')
const source = optional(ref)
const payment = { account: oneOf('card', 'run', 'pool'), source, credits: count }
const contribution: Guard<Fact<typeof payment>> = (x): x is Fact<typeof payment> => exact(x, payment)
const purpose = optional(oneOf('access', 'markIce', 'hostOnIce', 'host', 'install', 'replace', 'trash', 'discard',
  'recover', 'order', 'run', 'targetServer', 'mode', 'jackOut', 'fireSub', 'playOperation', 'moveUpgrade',
  'advance', 'removeAdvancement', 'derez', 'recycle', 'returnToDeck', 'draw', 'forfeit', 'psiBid',
  'preventDamage', 'removeTags', 'recoverAgenda', 'purge', 'optional', 'accessLimit'))
const mode: Guard<string> = (x): x is string => typeof x === 'string' && /^[a-z][a-z0-9_-]{0,63}$/.test(x) && !(x in Object.prototype)
const cost = { credits: optional(count), clicks: optional(count) }
const counterCost: Guard<CounterCost> = (x): x is CounterCost =>
  exact(x, { type: oneOf(...pumpCounters), count }) && (x as CounterCost).count > 0
const message: Guard<Message> = (x): x is Message => validMessageData(x) && english(x).length <= 8192
// Only the additional components belong here. Credits and clicks already
// have operands on the move, including when all credits must be stealth.
const surcharges = {
  steal: { net: count, returned: count, requirement: optional(message) },
  return: { returned: count },
  powerAndStealth: { returned: count },
  virus: { count, returned: count },
  grip: { count, returned: count },
  sacrifice: { draw: count, returned: count },
  discardOnly: { count },
} satisfies Record<string, Fields>
type AccessCost = {
  [K in keyof typeof surcharges]: { kind: K } & Fact<(typeof surcharges)[K]>
}[keyof typeof surcharges]
const accessCost = optional((x): x is AccessCost => !!x && typeof x === 'object' && 'kind' in x &&
  typeof x.kind === 'string' && Object.hasOwn(surcharges, x.kind) &&
  exact(x, { kind: oneOf(x.kind), ...surcharges[x.kind as keyof typeof surcharges] }))
const cardAction = { actor, card: ref, ...cost }
const targets = list(ref)
// A recording can refine a named trigger with its localized instruction.
// Old tapes retain their plain references. Hidden slots and deck order
// cannot carry that extra disclosure.
type OrderedTarget = CardRef | (Extract<CardRef, { id: string }> & { instruction: Message })
const orderedTarget: Guard<OrderedTarget> = (value): value is OrderedTarget => {
  if (ref(value)) return true
  if (!value || typeof value !== 'object' || !('instruction' in value)) return false
  const { instruction, ...source } = value
  return ref(source) && 'id' in source && message(instruction) && !!cardMention(instruction, cards[source.id])
}
const strength: Guard<typeof stealthChanges[number]> = (x): x is typeof stealthChanges[number] => stealthChanges.some(n => n === x)

// These allowlists serve as both the on-disk union and the file reader.
// Writers and the selected move variant always require an exact match.
const facts = {
  opening: {}, private: { actor }, legacy: { actor, message }, preference: { actor },
  // Only an authored solution records explicit pauses. Ordinary match
  // preferences stay private and are omitted by the replay writer.
  pause: { actor, when: oneOf(...pauses), enabled: (x): x is boolean => typeof x === 'boolean' },
  timing: { actor, window: oneOf(...Object.keys(timingChoices) as TimingChoice[]), policy: oneOf(...Object.keys(timingPolicies) as Policy[]) },
  concede: { actor }, respond: { actor }, 'cancel-order': { actor },
  keep: { actor }, mulligan: { actor }, 'end-turn': { actor }, pass: { actor }, 'jack-out': { actor },
  credit: { actor }, draw: { actor }, purge: { actor }, 'remove-tag': { actor },
  run: { actor, server, ...cost }, approach: { actor, server, ice: optional(ref) },
  play: cardAction, rez: cardAction, score: cardAction, advance: cardAction, expend: cardAction,
  trash: { ...cardAction, source, accessCost }, steal: { ...cardAction, accessCost }, leave: { actor, card: ref },
  install: { ...cardAction, server: optional(server), host: optional(ref), removed: optional(targets) },
  ability: { actor, source, accessCost, target: optional(ref), mode: optional(mode), index: optional(count), ...cost },
  subtypes: { actor, source, types: list(oneOf(...iceKinds2026)) },
  'stealth-pump': { actor, source, change: strength },
  'counter-pump': { actor, source, counter: oneOf(...pumpCounters), strengthGain: optional(count) },
  break: { actor, breaker: source, ice: ref, subroutines: list(count), counterBoost: optional(counterCost), breakCounter: optional(counterCost),
    cardPayment: optional((v): v is CardPayment | null => v === null || validCardPayment(v)), ...cost },
  subroutine: { actor, ice: ref, index: count, effect: oneOf('break', 'fire') },
  order: { actor, targets: list(orderedTarget), deck: (x): x is boolean => typeof x === 'boolean' },
  collect: { actor, targets, credits: count },
  discard: { actor, targets, endTurn: (x): x is boolean => typeof x === 'boolean' },
  select: { actor, targets, purpose, source },
  'archives-pass': { actor, tools: targets, targets: optional(targets) },
  bid: { actor, contest: oneOf('psi', 'trace'), credits: count, source },
  pay: { actor, ...payment, remaining: optional(list(contribution)) },
  choice: { actor, purpose, source, rowBreaker: source, reply: optional(oneOf('powerAccess', 'virusAccess', 'freeAccess', 'deposit')), instruction: optional(message), server: optional(server), mode: optional(mode), amount: optional(count),
    answer: optional((x): x is boolean => typeof x === 'boolean'), ...cost },
} satisfies Record<string, Fields>

export type PlaybackMove = {
  [K in keyof typeof facts]: { kind: K } & Fact<(typeof facts)[K]>
}[keyof typeof facts]

export type BasicClicks = { basicDraw: number; basicCredit: number }

// Each basic action costs one click, even when it draws multiple cards.
// Neither a private move nor an old caption identifies the action reliably.
export function advanceBasicClicks(counts: BasicClicks | undefined, side: Side, move: PlaybackMove) {
  if (!counts || move.kind === 'opening' || move.actor !== side) return counts
  if (move.kind === 'legacy' || move.kind === 'private') return
  if (move.kind === 'draw') return { ...counts, basicDraw: counts.basicDraw + 1 }
  if (move.kind === 'credit') return { ...counts, basicCredit: counts.basicCredit + 1 }
  return counts
}

export function validPlaybackMove(value: unknown): value is PlaybackMove {
  if (!value || typeof value !== 'object' || !('kind' in value) || typeof value.kind !== 'string' ||
      !Object.hasOwn(facts, value.kind)) return false
  if (!exact(value, { kind: oneOf(value.kind), ...facts[value.kind as keyof typeof facts] })) return false
  const move = value as PlaybackMove
  if ('accessCost' in move && move.accessCost) {
    const kind = move.accessCost.kind
    if (kind === 'steal' ? move.kind !== 'steal' : kind === 'discardOnly' ? move.kind !== 'ability' :
      move.kind !== 'trash' || (kind !== 'return' && !move.source)) return false
    if (kind === 'powerAndStealth' && move.credits === undefined) return false
  }
  if (move.kind === 'choice' && move.rowBreaker &&
      (move.mode !== 'keep' || !move.amount || !move.source || !('id' in move.rowBreaker) || !move.rowBreaker.uid || move.instruction || move.answer !== undefined || move.server)) return false
  if (move.kind === 'choice' && move.reply) {
    if (move.instruction || move.mode || move.server || (move.source && !('id' in move.source))) return false
    return move.reply === 'freeAccess'
      ? move.answer !== undefined && move.amount === undefined
      : move.amount !== undefined && move.answer === undefined
  }
  if (move.kind === 'choice' && move.instruction) {
    if (move.source && !('id' in move.source)) return false
    if ([move.answer, move.amount, move.mode].filter(x => x !== undefined).length !== 1 || move.server) return false
  }
  if (move.kind === 'install' && move.host && move.server) return false
  if (move.kind === 'order' && move.deck && move.targets.some(t => 'instruction' in t)) return false
  return move.kind !== 'timing' || !!parseStop('stop/' + move.window + '/' + move.policy, move.actor)
}

// Discard additions only. Keep fields known on *any* variant so a hidden
// target with an id or a private move with a card still fails validation.
const moveKeys = new Set(['kind', 'menu', ...Object.values(facts).flatMap(Object.keys)])
const refKeys = new Set([...references.flatMap(Object.keys), 'instruction'])
function knownReference(value: unknown): unknown {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return value
  const known = Object.fromEntries(Object.entries(value).filter(([key]) => refKeys.has(key)))
  if ('instruction' in known) known.instruction = recordedMessage(known.instruction)
  return known
}

export function readPlaybackMove(value: unknown): PlaybackMove {
  if (validPlaybackMove(value)) return value
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const move = Object.fromEntries(Object.entries(value).filter(([key]) => moveKeys.has(key)))
    // Preserve only recognized fields within structured costs and card references.
    for (const [key, field] of Object.entries(move)) {
      if (key === 'message' || key === 'instruction') move[key] = recordedMessage(field)
      else if (key === 'cardPayment' || key === 'accessCost') continue
      else if ((key === 'counterBoost' || key === 'breakCounter') && field && typeof field === 'object' && !Array.isArray(field)) {
        const { type, count } = field as CounterCost
        move[key] = { type, count }
      } else if (key === 'remaining' && Array.isArray(field) && field.length <= 512) {
        move[key] = field.map(s => s && { account: s.account, credits: s.credits,
          ...(s.source !== undefined && { source: knownReference(s.source) }) })
      } else if (Array.isArray(field) && field.length <= 512) move[key] = field.map(knownReference)
      else move[key] = knownReference(field)
    }
    if (validPlaybackMove(move)) return move
  }
  throw new ReplayReadError(msg('This replay is missing positions or decisions.'))
}

function destination(id: string): Message {
  switch (id) {
    case 'hq': return msg('HQ')
    case 'rd': return msg('R&D')
    case 'archives': return msg('Archives')
    case 'new': return msg('New remote')
    default: return named('Server {n}', { n: Number(id.slice(6)) })
  }
}
function name(card: CardRef): Message {
  if ('id' in card) return cardName(printedFace(cards[card.id], card.face))
  if ('server' in card) return serverSlot(destination(card.server), card.zone, card.position)
  return msg('Facedown card')
}

// The recording identifies physical copies. Number them only for display,
// using the same pre-install row the viewer could inspect at this step.
function replacements(move: Extract<PlaybackMove, { kind: 'install' }>, before?: View) {
  if (!move.removed) return
  const site = before?.servers.find(s => s.id === move.server)
  const removed = move.removed.map(card => {
    if (site && 'uid' in card && card.uid) {
      for (const zone of serverZones) {
        const index = site[zone].findIndex(f => f.uid === card.uid && f.id === card.id)
        if (index >= 0) return { card, slot: index + 1 }
      }
    }
    return { card, slot: 0 }
  })
  // Older recordings can omit a handle. Preserve their original order
  // rather than guessing a slot from a matching title.
  if (removed.every(r => r.slot)) removed.sort((a, b) => a.slot - b.slot)
  const cardsTrashed = removed.map(({ card, slot }) => slot ? msg('#{0} {1}', slot, name(card)) : name(card))
  return msg('Trash {0}', joinMessages(cardsTrashed, ', '))
}
function parts(...items: (Message | undefined)[]) {
  return joinMessages(items.filter((item): item is Message => !!item))
}
function selection(purpose: Extract<PlaybackMove, { kind: 'select' }>['purpose'], cards: Message): Message {
  switch (purpose) {
    case 'access': return msg('Access {0}', cards)
    case 'trash': return msg('Trash {0}', cards)
    case 'discard': return msg('Discard {0}', cards)
    case 'advance': return msg('Advance {0}', cards)
    case 'install': return msg('Install {0}', cards)
    case 'forfeit': return msg('Forfeit {0}', cards)
    case 'recycle': return msg('Shuffle {0}', cards)
    case 'playOperation': return msg('Play {0}', cards)
    case 'recover': case 'recoverAgenda': return parts(msg('Recover'), cards)
    case 'derez': return parts(msg('Derez'), cards)
    case 'host': case 'hostOnIce': return parts(msg('Host'), cards)
    case 'markIce': return parts(msg('Mark'), cards)
    case 'moveUpgrade': return parts(msg('Move'), cards)
    case 'replace': return parts(msg('Replace'), cards)
    case 'returnToDeck': return parts(msg('Return'), cards)
    case 'preventDamage': return parts(msg('Damage prevention'), cards)
    case 'purge': return parts(msg('Clear viruses'), cards)
    case 'removeAdvancement': return parts(msg('Remove {0}', msg('Advancement counters')), cards)
    case 'removeTags': return parts(msg('Remove tags'), cards)
    case 'draw': return parts(msg('Draw'), cards)
    case 'order': return parts(msg('Order'), cards)
    default: return msg('Select {0}', cards)
  }
}
function surcharge(cost?: AccessCost): Message | undefined {
  if (!cost) return
  const returned = 'returned' in cost && cost.returned ? msg('return {0} random cards', cost.returned) : undefined
  switch (cost.kind) {
    case 'return': return returned
    case 'steal': return parts(cost.net ? msg('{0} net damage', cost.net) : undefined, cost.requirement, returned)
    case 'powerAndStealth': return parts(counter(1, 'power'), returned)
    case 'virus': return parts(counter(cost.count, 'virus'), returned)
    case 'sacrifice': return parts(msg('Trash this card'), msg('Draw {0}', cost.draw), returned)
    case 'grip': case 'discardOnly': return parts(msg('Trash {0}', parts(msg('Grip'), msg('{0}', cost.count))), returned)
  }
}

function verb({ kind, source, mode }: Extract<PlaybackMove, { kind: 'choice' | 'ability' }>) {
  if (!mode) return
  if (!source || 'id' in source) {
    const label = printedMode(source?.id, kind, mode)
    if (label) return label
  }
  if (!source && kind === 'choice' && raidChoices[mode]) return raidChoices[mode]
  switch (mode) {
    case 'pump': return msg('Strength')
    case 'charge': return msg('Charge')
    case 'gain': return msg('Gain')
    case 'remove-tag': return msg('Remove a tag')
    case 'draw': return msg('Draw')
    case 'trash': return msg('Trash')
    case 'install': return msg('Install')
    case 'run': return msg('Run')
    case 'decline': return msg('Decline')
    case 'skip': return msg('Continue without running')
    case 'done': return msg('Done')
    case 'jack-out': return msg('Jack out')
    case 'break': return msg('Break subroutines')
    case 'hardware': return msg('hardware')
    case 'program': return msg('program')
    case 'resource': return msg('resource')
    case 'event': return msg('event')
    case 'agenda': return msg('agenda')
    case 'asset': return msg('asset')
    case 'ice': return msg('ice')
    case 'operation': return msg('operation')
    case 'upgrade': return msg('upgrade')
    case 'identity': return msg('identity')
    case 'deck': case 'stack': return msg('Stack')
    case 'grip': case 'hand': return msg('Grip')
    case 'discard': return msg('Heap')
    case 'top': return msg('Top')
    case 'bottom': return msg('Bottom')
    case 'none': return msg('None')
    case 'end': return msg('End the run')
    case 'take-tag': return msg('Take 1 tag')
    case 'untag': case 'remove-1-tag': return msg('Remove 1 tag')
    case 'remove-tags': return msg('Remove tags')
    case 'pay': return msg('Pay')
    case 'spend': case 'click': return msg('Spend')
    case 'advance': return msg('Advance')
    case 'connection': return msg('Connection')
    case 'virtual': return msg('Virtual')
    case 'shuffle': return msg('Shuffle')
    case 'draw-1': case 'draw-1-card': return msg('Draw {0} card', 1)
    case 'draw-2': case 'draw-2-cards': return msg('Draw {0} cards', 2)
    case 'gain-1-credit': return msg('Gain 1 credit')
    case 'gain-2-credits': return msg('Gain {0}₡', 2)
    case 'gain-4-credits': return msg('Gain {0}₡', 4)
    case 'gain-1-click': return msg('Gain 1 click')
    case 'publicity': return msg('Bad publicity')
    case 'damage': case 'net': return msg('Damage')
    case 'resolve': return msg('Resolve')
    case 'credits': return msg('Credits')
    case 'host': return msg('Host')
  }
}

// The renderer is the only place where a play acquires wording. Credit
// quotes are choices, not proof of payment (an interrupt may change one).
export function moveMessage(move: PlaybackMove, before?: View): Message {
  const price = 'credits' in move && move.credits !== undefined ? msg('{0}₡', move.credits) : undefined
  const clicks = 'clicks' in move && move.clicks
    ? named(move.clicks === 1 ? '{n} click' : '{n} clicks', { n: move.clicks }) : undefined
  const from = 'source' in move && move.source ? name(move.source) : undefined
  switch (move.kind) {
    case 'opening': return msg('Opening deal')
    case 'private': return msg(move.actor === 'corp' ? 'corp decision' : 'runner decision')
    case 'legacy': return move.message
    case 'preference': return msg('Change window preference')
    case 'pause': return joinMessages([
      msg(pauseSettings[move.when].label),
      msg(move.enabled ? 'On' : 'Off'),
    ])
    case 'timing': return joinMessages([msg(timingChoices[move.window]), msg(timingPolicies[move.policy])])
    case 'concede': return msg('Concede')
    case 'respond': return msg('Respond between clicks')
    case 'cancel-order': return msg('Stop planned order')
    case 'keep': return msg('Keep hand')
    case 'mulligan': return msg('Redraw hand')
    case 'credit': return msg('Gain 1 credit')
    case 'draw': return msg('Draw')
    case 'end-turn': return msg('End turn')
    case 'pass': return msg('Pass priority')
    case 'approach': return msg('Approach {0}', move.ice ? name(move.ice) : destination(move.server))
    case 'jack-out': return msg('Jack out')
    case 'purge': return msg('Purge virus counters · 3 clicks')
    case 'remove-tag': return msg('Remove a tag')
    case 'run': return parts(msg('Run {0}', destination(move.server)), price, clicks)
    case 'play': return parts(msg('Play {0}', name(move.card)), price, clicks)
    case 'rez': return parts(msg('Rez {0}', name(move.card)), price)
    case 'score': return msg('Score {0}', name(move.card))
    case 'advance': return parts(msg('Advance {0}', name(move.card)), price)
    case 'trash': return parts(from, msg('Trash {0}', name(move.card)),
      move.accessCost?.kind === 'powerAndStealth' ? credits(move.credits!, true) : price, surcharge(move.accessCost))
    case 'steal': return parts(msg('Steal {0}', name(move.card)), price, clicks, surcharge(move.accessCost))
    case 'leave': return parts(msg('Leave card'), name(move.card))
    case 'expend': return parts(msg('Expend'), name(move.card), price, clicks)
    case 'install': return parts(msg('Install {0}', name(move.card)),
      move.host && parts(msg('Host'), name(move.host)), move.server ? destination(move.server) : undefined,
      replacements(move, before), price, clicks)
    case 'ability': return parts(from, move.mode === 'remove-access' ? msg('Remove from game') :
      move.mode === 'discard-only' ? surcharge(move.accessCost) : verb(move) ?? msg('Ability'),
      move.index === undefined ? undefined : msg('#{0}', move.index + 1), move.target && name(move.target), price, clicks)
    case 'subtypes': return parts(from, joinMessages(move.types.map(subtypeName), ' + '))
    case 'stealth-pump': return parts(from, choiceAsMessage({ kind: 'stealth', change: move.change }))
    case 'counter-pump': return parts(from, choiceAsMessage({ kind: 'counterPump', type: move.counter, strengthGain: move.strengthGain }))
    case 'break': {
      const rows = joinMessages(move.subroutines.map(index => msg('#{0}', index + 1)), ', ')
      return parts(move.breaker && name(move.breaker), name(move.ice), msg('Break {0}', rows),
        (move.cardPayment || move.clicks || move.breakCounter || move.counterBoost) && !move.credits ? undefined : price, clicks,
        move.breakCounter && counter(move.breakCounter.count, move.breakCounter.type),
        move.counterBoost && counter(move.counterBoost.count, move.counterBoost.type),
        move.cardPayment ? cardPaymentMessage(move.cardPayment) : undefined)
    }
    case 'subroutine': return parts(name(move.ice), msg(move.effect === 'fire' ? 'Resolve {0}' : 'Break {0}', msg('#{0}', move.index + 1)))
    case 'order': return parts(msg(move.deck ? 'R&D order' : 'Resolve in order'),
      joinMessages(move.targets.map(part => 'instruction' in part ? part.instruction : name(part)), ' → '))
    case 'collect': return parts(msg('Collect {0}₡', move.credits), joinMessages(move.targets.map(name), ', '))
    case 'discard': return parts(move.endTurn ? msg('End turn') : undefined, msg('Discard {0}', joinMessages(move.targets.map(name), ', ')))
    case 'select': return parts(from, selection(move.purpose, joinMessages(move.targets.map(name), ', ')))
    case 'archives-pass': return parts(
      declineRestMessage('skip-faceup', joinMessages(move.tools.map(name), ', ')),
      move.targets && joinMessages(move.targets.map(name), ', '),
    )
    case 'bid': return parts(from, msg(move.contest === 'psi' ? 'Psi game' : move.actor === 'corp' ? 'Boost trace' : 'Boost link'), price)
    case 'pay': {
      const shares = move.remaining ? [move, ...move.remaining].filter(s => s.credits) : [move]
      return joinMessages(shares.map(s => msg('{0}₡ from {1}', s.credits,
        s.source ? name(s.source) : msg(s.account === 'run' ? 'Run credits' : 'Credit pool'))))
    }
    case 'choice': {
      if (move.reply === 'deposit') return parts(from, joinMessages([msg('Credit pool'), msg('Place {0}₡', move.amount!)], ' → '))
      if (move.reply) {
        const n = move.amount ?? Number(move.answer)
        if (!n) return parts(from, msg('Decline'))
        const spend = move.reply === 'powerAccess' ? msg('Spend {0}', counter(n, 'power')) : undefined
        return parts(from, spend, msg('Access +{0}', n))
      }
      if (move.amount !== undefined && move.mode) {
        const row = msg('#{0}', move.amount)
        switch (move.mode) {
          case 'order': return parts(from, msg('Order'), row)
          case 'copy': return parts(from, msg('Copy'), row)
          case 'keep': case 'keep-paid': {
            const breaker = move.rowBreaker
            const copies = breaker && 'id' in breaker ? before?.rig.filter(p => p.id === breaker.id) : undefined
            const slot = breaker && 'uid' in breaker && copies && copies.length > 1 ? copies.findIndex(p => p.uid === breaker.uid) : -1
            const paid = breaker && (slot < 0 ? name(breaker) : msg('#{0} {1}', slot + 1, name(breaker)))
            return parts(paid && msg('Trash {0}', paid), from, msg('Break all except #{0}', move.amount))
          }
        }
      }
      if (isDeclineRestMode(move.mode) && from)
        return declineRestMessage(move.mode, from)
      // Older recordings could supply both an amount and a complete
      // caption. A caption cannot override a separately recorded number.
      if (move.instruction && move.amount !== undefined) {
        if (move.instruction.key === 'Place {0}₡') return parts(from, msg('Place {0}₡', move.amount))
        return parts(from, msg('{0}', move.amount), price, clicks)
      }
      if (move.instruction) return parts(from, move.instruction)
      if (move.purpose === 'access' && move.server) return msg(move.server === 'hq' ? 'Random card from HQ' : 'Next card from R&D')
      const answer = move.answer === undefined ? undefined : msg(move.answer ? 'Yes' : 'No')
      const value = move.amount === undefined ? undefined : msg('{0}', move.amount)
      const target = move.server ? destination(move.server) : undefined
      return parts(from, answer ?? value ?? target ?? verb(move) ?? msg('Decision'), price, clicks)
    }
  }
}
