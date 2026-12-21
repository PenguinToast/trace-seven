import { cards, printedFace } from '../catalog.ts'
import { runIce } from '../decisionLabels.ts'
import { raidChoices } from '../heist/playback.ts'
import { printedMode, recordedMode } from './cards/modeLabels.ts'
import type { Action, CounterCost, Face, MovePlan, Side, View } from '../types.ts'
import { counter } from './logMessages.ts'
import { breakCost } from './breakPlan.ts'
import { orderedFundingPlan } from './fundingPlan.ts'
import { choiceAsMessage, declineRestMessage, iceKinds2026, isDeclineRestMode, pumpCounters, stealthChanges, subtypeName } from './gameplayMessages.ts'
import { cardName, english, joinMessages, msg, named, recordedMessage, serverSlot, validMessageData, type Message } from './messages.ts'
import { isPreferenceKey, parseStop, pauses, pauseSettings, timingChoices, timingPolicies, type Policy, type TimingChoice } from './timing.ts'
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
const cardAction = { actor, card: ref, ...cost }
const targets = list(ref)
const message: Guard<Message> = (x): x is Message => validMessageData(x) && english(x).length <= 8192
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
  trash: { ...cardAction, source }, steal: cardAction, leave: { actor, card: ref },
  install: { ...cardAction, server: optional(server), host: optional(ref), removed: optional(targets) },
  ability: { actor, source, target: optional(ref), mode: optional(mode), index: optional(count), ...cost },
  subtypes: { actor, source, types: list(oneOf(...iceKinds2026)) },
  'stealth-pump': { actor, source, change: strength },
  'counter-pump': { actor, source, counter: oneOf(...pumpCounters) },
  break: { actor, breaker: source, ice: ref, subroutines: list(count), counterBoost: optional(counterCost), breakCounter: optional(counterCost), ...cost },
  subroutine: { actor, ice: ref, index: count, effect: oneOf('break', 'fire') },
  order: { actor, targets, deck: (x): x is boolean => typeof x === 'boolean' },
  collect: { actor, targets, credits: count },
  discard: { actor, targets, endTurn: (x): x is boolean => typeof x === 'boolean' },
  select: { actor, targets, purpose, source },
  'archives-pass': { actor, tools: targets, targets: optional(targets) },
  bid: { actor, contest: oneOf('psi', 'trace'), credits: count, source },
  pay: { actor, ...payment, remaining: optional(list(contribution)) },
  choice: { actor, purpose, source, server: optional(server), mode: optional(mode), amount: optional(count),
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

export function basicClickCounter(side: Side) {
  let counts: BasicClicks | undefined = { basicDraw: 0, basicCredit: 0 }
  return {
    add(move: PlaybackMove) {
      counts = advanceBasicClicks(counts, side, move)
    },
    get counts() { return counts },
  }
}

export function validPlaybackMove(value: unknown): value is PlaybackMove {
  if (!value || typeof value !== 'object' || !('kind' in value) || typeof value.kind !== 'string' ||
      !Object.hasOwn(facts, value.kind)) return false
  if (!exact(value, { kind: oneOf(value.kind), ...facts[value.kind as keyof typeof facts] })) return false
  const move = value as PlaybackMove
  if (move.kind === 'install' && move.host && move.server) return false
  return move.kind !== 'timing' || !!parseStop('stop/' + move.window + '/' + move.policy, move.actor)
}

// Discard additions only. Keep fields known on *any* variant so a hidden
// target with an id or a private move with a card still fails validation.
const moveKeys = new Set(['kind', 'menu', ...Object.values(facts).flatMap(Object.keys)])
const refKeys = new Set(references.flatMap(Object.keys))
function knownReference(value: unknown): unknown {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return value
  return Object.fromEntries(Object.entries(value).filter(([key]) => refKeys.has(key)))
}

export function readPlaybackMove(value: unknown): PlaybackMove {
  if (validPlaybackMove(value)) return value
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const move = Object.fromEntries(Object.entries(value).filter(([key]) => moveKeys.has(key)))
    // Preserve only recognized fields within structured costs and card references.
    for (const [key, field] of Object.entries(move)) {
      if (key === 'message') move[key] = recordedMessage(field)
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

function visible(view: View, key?: string, id?: string): CardRef {
  if (key) {
    const ice = view.run?.temporaryIce
    if (ice?.id && ice.uid === key) return { id: ice.id, uid: ice.uid }
    const find = (card: Face): Face | undefined => card.uid === key ? card : card.hosted?.map(find).find(Boolean)
    for (const site of view.servers) for (const zone of serverZones) {
      for (const [i, face] of site[zone].entries()) {
        const card = find(face)
        if (card?.id) return { id: card.id, uid: card.uid }
        // A private reveal identifies the print for this decision only.
        // The server slot still conceals the physical copy on the board.
        if (face.uid === key) return id ? { id } : { server: site.id, zone, position: i + 1 }
      }
    }
    for (const p of [view.corp, view.runner]) {
      for (const card of [p.identity, ...p.hand, ...p.scored, ...p.discard, ...p.other]) {
        const found = find(card)
        if (found?.id) return { id: found.id, uid: found.uid, ...(found === p.identity && found.face && { face: found.face }) }
      }
    }
    for (const card of view.rig) {
      const found = find(card)
      if (found?.id) return { id: found.id, uid: found.uid }
    }
  }
  // A search result or private access may reveal a print without making its
  // physical copy trackable. Never persist a handle merely supplied by a plan.
  return id ? { id } : { hidden: true }
}

// If the answer didn't take effect in this step, only the pass is public.
// An automatic response can already have canceled it by the next frame.
export function resolvedMove(move: PlaybackMove, result: 'deferred' | void): PlaybackMove {
  if (result === 'deferred' && 'actor' in move)
    return { kind: 'pass', actor: move.actor }
  return move
}

export function playedMove(view: View, key: string, plan: MovePlan = {}, actor: Side = view.side, choice?: string): PlaybackMove {
  if (key === 'concede' || key === 'cancel-order') return { kind: key, actor }
  if (key === 'respond' || key.startsWith('respond/')) return { kind: 'respond', actor }
  if (isPreferenceKey(key)) return { kind: 'preference', actor }
  const option = (k: string) => {
    const action = view.actions.find(a => a.key === k)
    if (!action) throw Error('Missing recorded action')
    return action
  }
  const a = option(key)
  const target = (item: Action) => visible(view, item.card, item.id)
  const source = view.focus ? visible(view, view.focus.uid, view.focus.id) : undefined
  if (view.programInstall && plan.trashInstalled?.length)
    return { kind: 'select', actor, purpose: 'trash', source, targets: plan.trashInstalled.map(id => visible(view, id)) }
  if (plan.discards) return { kind: 'discard', actor, endTurn: a.kind === 'end-turn',
    targets: plan.discards.map(id => visible(view, id)) }
  if (plan.orderKeys) return { kind: 'order', actor, deck: false, targets: plan.orderKeys.map(k => target(option(k))) }
  if (plan.pickKeys) {
    const chosen = plan.pickKeys.map(option)
    if (a.mode === 'skip-faceup') {
      const tools = chosen.filter(x => x.accessSource).map(x => ({ id: x.accessSource! }))
      const scope = chosen.filter(x => x.card)
      return { kind: 'archives-pass', actor, tools, ...(scope.length && { targets: scope.map(target) }) }
    }
    const targets = chosen.map(target)
    if (a.triggerIncome) return { kind: 'collect', actor, targets, credits: chosen.reduce((n, x) => n + (x.triggerIncome ?? 0), 0) }
    if (view.pickProgress?.orderedPrints) return { kind: 'order', actor, targets, deck: true }
    return { kind: 'select', actor, targets, purpose: a.pickPurpose, source }
  }
  const quote = { credits: a.creditCost ?? a.installCost, clicks: a.clickCost }
  const card = target(a)
  if (a.triggerSubject) return { kind: 'ability', actor, source: card, target: visible(view, a.triggerSubject) }
  if (plan.breakPlan && a.paidSub)
    return { kind: 'break', actor, breaker: source, ice: visible(view, plan.breakPlan.ice),
      subroutines: [...plan.breakPlan.subs], credits: a.paidSub.price }
  if (plan.breakPlan && a.breakQuote) {
    const { ice, subs } = plan.breakPlan
    return { kind: 'break', actor, breaker: card, ice: visible(view, ice), subroutines: [...subs], ...breakCost(a.breakQuote, subs.length) }
  }
  switch (a.message?.kind) {
    case 'iceType': return { kind: 'subtypes', actor, source, types: [a.message.type] }
    case 'iceTypes': return { kind: 'subtypes', actor, source, types: [...a.message.types] }
    case 'stealth': return { kind: 'stealth-pump', actor, source: card, change: a.message.change }
    case 'counterPump': return { kind: 'counter-pump', actor, source: card, counter: a.message.type }
  }
  if (a.dynamic === 'auto-pump-and-break' && view.run?.ice) {
    const ice = runIce(view)
    const subs = ice?.subs?.flatMap((sub, index) => !sub.fired && !sub.broken ? [index] : [])
    if (ice && subs?.length) return { kind: 'break', actor, breaker: card, ice: visible(view, ice.uid), subroutines: subs,
      credits: quote.credits ?? 0, clicks: quote.clicks ?? 0,
      ...(a.counterBoost && { counterBoost: a.counterBoost }), ...(a.breakCounter && { breakCounter: a.breakCounter }) }
  }
  const destination = a.server ?? a.fixedServer ?? a.serverInstall?.server
  if (a.serverInstall || a.pickPurpose === 'install' && (a.card || a.server) ||
      a.kind === 'play' && a.id && !['event', 'operation'].includes(cards[a.id]?.type)) {
    // The ice quote assumes the Corp keeps every existing layer.
    if (a.serverInstall?.zone === 'ice' && a.serverInstall.cost !== undefined && plan.trashInstalled?.length) {
      const { cost, emptyCost } = a.serverInstall
      const n = plan.trashInstalled.length
      quote.credits = emptyCost !== undefined && n === view.servers.find(s => s.id === destination)?.ice.length
        ? emptyCost : Math.max(emptyCost ?? 0, cost - n)
    }
    // The install picker encodes a host as "host/<uid>". Resolve it
    // against the acting seat before writing a visible card reference.
    const site = destination?.startsWith('host/')
      ? { host: visible(view, destination.slice('host/'.length)) } : { server: destination }
    return { kind: 'install', actor, card: a.card || a.id ? card : source ?? card, ...site,
      removed: plan.trashInstalled?.length ? plan.trashInstalled.map(id => visible(view, id)) : undefined, ...quote }
  }
  if (a.subIndex !== undefined || a.pickPurpose === 'fireSub' && typeof a.mode === 'number')
    return { kind: 'subroutine', actor, ice: a.pickPurpose === 'fireSub' && view.focus?.id && cards[view.focus.id]?.type === 'ice'
      ? source! : view.run?.ice ? visible(view, view.run.ice) : source ?? card,
      index: a.subIndex ?? Number(a.mode), effect: a.pickPurpose === 'fireSub' ? 'fire' : 'break' }
  if (a.access === 'trash' && a.accessSource)
    return { kind: 'trash', actor, card: source ?? card, source: visible(view, a.accessUid, a.accessSource), ...quote }
  if (a.access && a.access !== 'ability') return a.access === 'leave'
    ? { kind: 'leave', actor, card: source ?? card }
    : { kind: a.access, actor, card: source ?? card, ...quote }
  if (a.access === 'ability') return { kind: 'ability', actor,
    source: visible(view, a.accessUid, a.accessSource), target: source, ...quote }
  if (isDeclineRestMode(a.mode)) {
    const id = a.mode === 'skip-faceup' ? a.accessSource : a.id
    if (id) return { kind: 'choice', actor, mode: a.mode, source: { id } }
  }
  if (typeof a.mode === 'number') {
    const contest = view.psiBid ? 'psi' : view.traceBid ? 'trace' : undefined
    if (contest) return { kind: 'bid', actor, contest, credits: a.mode, source }
    if (view.funding) {
      const accounts = view.funding.sources.filter(s => s.assigned === undefined)
      const share = (i: number, credits: number) => ({
        account: accounts[i].kind, credits,
        source: accounts[i].kind === 'card' ? visible(view, accounts[i].uid) : undefined,
      })
      const split = plan.fundingPlan && orderedFundingPlan(view.funding, plan.fundingPlan)
      if (plan.fundingPlan && split?.[0]?.amount !== a.mode) throw Error('Invalid recorded payment')
      const remaining = split?.slice(1).map(({ amount }, i) => share(i + 1, amount))
      return { kind: 'pay', actor, ...share(0, a.mode), ...(remaining?.length ? { remaining } : {}) }
    }
  }
  switch (a.kind) {
    case 'keep': case 'mulligan': case 'end-turn': case 'jack-out':
    case 'credit': case 'draw': case 'purge': case 'remove-tag':
      return { kind: a.kind, actor }
    case 'continue': {
      if (view.phase !== 'movement' || view.window || !view.run) return { kind: 'pass', actor }
      const { server, position } = view.run
      const next = view.servers.find(s => s.id === server)?.ice[position - 2]
      return { kind: 'approach', actor, server, ice: next && visible(view, next.uid) }
    }
    case 'run': return { kind: 'run', actor, server: a.server!, ...quote }
    case 'play': case 'rez': case 'score': case 'advance': case 'expend':
      return { kind: a.kind, actor, card, ...quote }
    case 'trash-resource': return { kind: 'trash', actor, card, ...quote }
    case 'ability': case 'runner-ability': case 'dynamic-ability':
      return { kind: 'ability', actor, source: card, index: a.abilityIndex, target: a.target ? visible(view, a.target) : undefined,
        mode: a.abilityMode ?? (a.dynamic === 'pump' ? 'pump' : a.breakCount ? 'break' : undefined), ...quote }
  }
  if (a.kind === 'select' || a.cardPick || a.kind === 'choice' && (a.card || a.id)) return { kind: 'select', actor, source, targets: [card], purpose: a.pickPurpose }
  if (a.pickPurpose === 'run' && server(a.mode)) return { kind: 'run', actor, server: a.mode, ...quote }
  const value = typeof a.mode === 'string' && /^\d{1,6}$/.test(a.mode) ? Number(a.mode) : a.mode ?? choice
  return { kind: 'choice', actor, source, purpose: a.pickPurpose, answer: a.answer,
    server: destination ?? (server(value) ? value : a.pickPurpose === 'access' ? view.run?.server : undefined),
    mode: mode(value) && !server(value) ? recordedMode(view, value) : undefined, amount: count(value) ? value : undefined, ...quote }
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
function parts(...items: (Message | undefined)[]) {
  return joinMessages(items.filter((item): item is Message => !!item))
}
function selection(purpose: Action['pickPurpose'], cards: Message): Message {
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
    case 'order': return parts(msg('Order'), cards)
    default: return msg('Select {0}', cards)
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
export function moveMessage(move: PlaybackMove): Message {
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
    case 'trash': return parts(from, msg('Trash {0}', name(move.card)), price)
    case 'steal': return parts(msg('Steal {0}', name(move.card)), price)
    case 'leave': return parts(msg('Leave card'), name(move.card))
    case 'expend': return parts(msg('Expend'), name(move.card), price, clicks)
    case 'install': return parts(msg('Install {0}', name(move.card)),
      move.host && parts(msg('Host'), name(move.host)), move.server ? destination(move.server) : undefined,
      move.removed && msg('Trash {0}', joinMessages(move.removed.map(name), ', ')), price, clicks)
    case 'ability': return parts(from, verb(move) ?? msg('Ability'),
      move.index === undefined ? undefined : msg('#{0}', move.index + 1), move.target && name(move.target), price, clicks)
    case 'subtypes': return parts(from, joinMessages(move.types.map(subtypeName), ' + '))
    case 'stealth-pump': return parts(from, choiceAsMessage({ kind: 'stealth', change: move.change }))
    case 'counter-pump': return parts(from, choiceAsMessage({ kind: 'counterPump', type: move.counter }))
    case 'break': {
      const rows = joinMessages(move.subroutines.map(index => msg('#{0}', index + 1)), ', ')
      return parts(move.breaker && name(move.breaker), name(move.ice), msg('Break {0}', rows),
        move.breakCounter && !move.credits ? undefined : price, clicks,
        move.breakCounter && counter(move.breakCounter.count, move.breakCounter.type),
        move.counterBoost && counter(move.counterBoost.count, move.counterBoost.type))
    }
    case 'subroutine': return parts(name(move.ice), msg(move.effect === 'fire' ? 'Resolve {0}' : 'Break {0}', msg('#{0}', move.index + 1)))
    case 'order': return parts(msg(move.deck ? 'R&D order' : 'Resolve in order'), joinMessages(move.targets.map(name), ' → '))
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
      if (isDeclineRestMode(move.mode) && from)
        return declineRestMessage(move.mode, from)
      if (move.purpose === 'access' && move.server) return msg(move.server === 'hq' ? 'Random card from HQ' : 'Next card from R&D')
      const answer = move.answer === undefined ? undefined : msg(move.answer ? 'Yes' : 'No')
      const value = move.amount === undefined ? undefined : msg('{0}', move.amount)
      const target = move.server ? destination(move.server) : undefined
      return parts(from, answer ?? value ?? target ?? verb(move) ?? msg('Decision'), price, clicks)
    }
  }
}
