import { winLabels } from '../outcomes.ts'
import { contactIds } from '../heist/contacts.ts'
import { landmarks, prepJobs } from '../heist/model.ts'
import type { SystemView } from '../heist/rules.ts'
import type { HeistView } from '../heist/rules.ts'
import { systemIds } from '../heist/systems.ts'
import { corpPlans } from '../heist/plans.ts'
import { cards } from '../catalog.ts'
import { recordedToken as token, validCardAction, validEffectCause, validEventRef } from './effectCause.ts'
import { eventByRef, type eventStream } from './eventWindow.ts'
import { rowIds } from './breakPlan.ts'
import { effectTypes, validCardPayment, validOpaqueId } from '../types.ts'
import { trashOwner } from './recordedLinks.ts'
import { english, readMessageData, validMessageData } from './messages.ts'
import { playbackVersion, replayFormatVersion, type Tape } from '../protocol.ts'
import type { Action, BoardEvent, BoardReceipt, CardAction, EffectCause, EventId, EventRef, Face, Player, ResourceChange, StatChange, SubroutineBreak, View } from '../types.ts'

// Files contain projected boards only. Validate before passing them to the
// renderer, including optional fields used only by an animation or inspector.
// Keep additive fields out of both the player and subsequent exports.
type Budget = { depth: number; remaining: number; format: number; stored?: boolean }
export const positionBudget = (format: number = replayFormatVersion): Budget => ({ depth: 0, remaining: 8192, format })
type Rule = (v: unknown, budget: Budget) => boolean
type Fields<T> = Record<keyof T, Rule>
export const object = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)
export const text = (v: unknown) => typeof v === 'string' && v.length <= 8192
// Bound hosted trees and lists before restoring compact messages. Then
// validate all regenerated captions using the same limits as v1 imports.
const expanded = (rule: Rule): Rule => (v, budget) => budget.format === replayFormatVersion ? rule(v, budget) : v === undefined
const legacyControl = (rule: Rule): Rule => (v, budget) => v === undefined || (budget.format !== playbackVersion && rule(v, budget))
const caption = expanded(text)
const card = (v: unknown, budget?: Budget) => typeof v === 'string' && (!!budget?.stored || Object.hasOwn(cards, v))
const integer = (v: unknown) => Number.isSafeInteger(v) && Math.abs(v as number) <= 1_000_000
const count = (v: unknown) => integer(v) && (v as number) >= 0
const ordinal = (v: unknown) => count(v) && v !== 0
const nonzero = (v: unknown) => integer(v) && v !== 0
// Clicks and agenda goals create one DOM node per unit.
const pips = (v: unknown) => integer(v) && Math.abs(v as number) <= 128
const bool = (v: unknown) => typeof v === 'boolean'
const oneOf = (...values: string[]) => (v: unknown) => typeof v === 'string' && values.includes(v)
const side = oneOf('corp', 'runner')
const damageType = oneOf('meat', 'net', 'core')
const opt = (rule: Rule): Rule => (v, budget) => v === undefined || rule(v, budget)
const list = (rule: Rule, limit = 512): Rule => (v, budget) =>
  Array.isArray(v) && (budget.stored || v.length <= limit) && v.every(item => rule(item, budget))
const dictionary = (key: Rule, value: Rule): Rule => (v, budget) =>
  object(v) && (budget.stored || Object.keys(v).length <= 512) && Object.keys(v).every(k => key(k, budget) && value(v[k], budget))

function shape(fields: Record<string, Rule>): Rule {
  const entries = Object.entries(fields)
  return (v, budget) => {
    // Hosted cards form trees. Limit the whole position as well as each pile.
    if (!object(v)) return false
    if (++budget.depth > 32 || --budget.remaining < 0) return false
    for (const key in v) if (!Object.hasOwn(fields, key)) delete v[key]
    for (const [key, check] of entries) if (!check(v[key], budget)) return false
    budget.depth--
    return true
  }
}

const subEffect = shape({
  installRequired: opt(bool),
  installFrom: opt(oneOf('hq', 'archives', 'hqArchives', 'rd5')), iceOnly: opt(oneOf('outer', 'inward', 'inwardBioroid')),
  replacement: opt(text), copySub: opt(bool),
  end: opt(oneOf('run', 'unless', 'conditional')), damage: opt(integer), noSteal: opt(bool), noSpend: opt(bool),
  endOnOddCost: opt(bool), damagePerTag: opt(bool), core: opt(bool), tag: opt(bool), trash: opt(bool), returnToGrip: opt(bool),
  selfTrash: opt(bool), safeToFire: opt(bool), runnerGain: opt(count), credit: opt(bool), creditLoss: opt(count),
})
const faces = list((v, budget) => face(v, budget))
const abilityLimits = opt(list(shape({ label: text, used: bool }), 8))
const strengthShape = shape({ label: object, amount: integer, until: opt(oneOf('run')) })
const strengthSource: Rule = (v, budget) => {
  if (!object(v) || !strengthShape(v, budget)) return false
  const label = readMessageData(v.label)
  if (!label || !text(english(label))) return false
  if (label !== v.label) v.label = label
  return true
}
const faceShape = shape({
  uid: token, id: opt(card), seenId: opt(card), otherZone: opt(oneOf('resolving', 'removed', 'aside')),
  rezzed: opt(bool), facedown: opt(bool), installedThisTurn: opt(bool), counters: opt(dictionary(token, integer)),
  recurringCredit: opt(v => v === true), stealthCredit: opt(v => v === true),
  points: opt(integer), pointsModifier: opt(integer), hostedCondition: opt(v => v === true),
  hosted: opt(faces), hostedSide: opt(side), strength: opt(integer), iceTypes: opt(list(text)), advancement: opt(integer),
  strengthSources: opt(list(strengthSource)),
  hostedState: opt(oneOf('installed', 'held')), suppressesHost: opt(v => v === true), scoreEffect: opt(bool),
  turnLimits: abilityLimits, runLimits: abilityLimits,
  blockedServers: opt(list(oneOf('hq', 'rd', 'archives', 'remote'), 4)),
  suppressed: opt(shape({ source: card, until: oneOf('event', 'run', 'corpTurn', 'nextCorpTurn') })),
  subs: opt(list(shape({ rowId: opt(validOpaqueId), label: caption, labelMessage: opt(object), broken: bool, fired: bool, granted: opt(bool), subEffect: opt(subEffect) }))),
  selected: legacyControl(bool), face: opt(count), title: opt(text),
} satisfies Fields<Omit<Face, 'overadvanceBenefit'>>)
const face: Rule = (v, budget) => faceShape(v, budget) && object(v) &&
  (!Array.isArray(v.subs) || !v.subs.some(row => row.rowId !== undefined) || !!rowIds(v.subs)) &&
  (v.seenId === undefined || (v.id === undefined && !v.rezzed)) &&
  (!(v.recurringCredit || v.stealthCredit) || (v.id !== undefined && !v.facedown && v.hostedState !== 'held')) &&
  (!v.hostedCondition || (v.id !== undefined && !v.facedown && v.hostedState === 'held')) &&
  (v.pointsModifier === undefined || v.hostedCondition === true) &&
  (v.points === undefined || (v.id !== undefined && !v.facedown)) &&
  (v.strengthSources === undefined || (v.id !== undefined && v.strength !== undefined))
const player = shape({
  identity: (v, budget) => face(v, budget) && object(v) && card(v.id, budget),
  identityAbility: legacyControl(shape({ caption: text, clickCost: count, creditCost: opt(count), used: opt(bool) })),
  hand: faces, discard: faces, scored: faces, other: faces, deck: count, deckOrder: opt(list(card)),
  credits: integer, points: integer, goal: pips, clicks: pips, handSize: integer,
  handSizeSources: opt(list(shape({ id: card, uid: token, amount: integer }))),
  memorySources: opt(list(shape({ uid: token, amount: integer }))),
  memory: opt(integer), maxMemory: opt(integer), tagPrice: opt(integer), tags: opt(integer), badPub: opt(integer),
  playedDouble: opt(bool), playedRunEvent: opt(bool), trashableAccess: opt(bool),
} satisfies Fields<Player>)
// Structured captions must match the original projected text. The content
// checks run after shape validation, when both fields are available.
const counterCost = opt(shape({ type: oneOf('power', 'virus'), count: ordinal }))
const breakQuote = {
  trashSelf: opt(v => v === true), cardPayment: opt(validCardPayment), fixedBatch: opt(v => v === true),
  counterBoost: counterCost,
  breakCounter: opt(shape({ type: oneOf('power', 'virus'), count: ordinal, from: opt(oneOf('installed')) })),
  ice: token, eligible: list(count), native: opt(list(count)), nativeLimit: opt(count), max: count,
  boost: integer, price: integer, per: integer, clicks: opt(integer), otherCost: opt(text), otherCostMessage: opt(object), exact: opt(count),
}
const action = shape({
  repeatKey: opt(v => typeof v === 'string' && /^[A-Za-z0-9_-]{43}$/.test(v)),
  quickAbility: opt(shape({ repeat: opt(v => v === true), spend: counterCost })),
  boostCredits: opt(count), counterBoost: counterCost, breakCounter: counterCost,
  key: text, kind: token, label: caption, labelMessage: opt(object), id: opt(card), card: opt(token), server: opt(token), target: opt(token),
  dynamic: opt(text), secondary: opt(bool), playWarning: opt(text), playWarningMessage: opt(object),
  emptyPurge: opt(bool), subIndex: opt(count), subEffect: opt(subEffect),
  exceptSub: opt(count), protectSub: opt(count), orderSub: opt(count), breakingCard: opt(token),
  paidSub: opt(shape({ ice: token, eligible: list(count), price: count, skipRepeats: opt(bool) })),
  discardCount: opt(count), replaces: opt(list(text)), installCost: opt(integer), fixedServer: opt(token),
  runTargets: opt(list(token)), iceHosts: opt(list(token)), passOnApproach: opt(bool),
  rigHosts: opt(list(shape({ uid: token, cost: count }))),
  trashFromHQ: opt(count), poolAfter: opt(count), creditCost: opt(v => v === null || integer(v)), breakCount: opt(integer),
  encounterBreak: opt(token), breakMode: opt(text), abilityMode: opt(text),
  clickCost: opt(integer), singleClick: opt(v => v === true), cardPick: opt(bool), pickGain: opt(count), pickVerb: opt(text), pickVerbMessage: opt(object),
  knownTarget: opt(card), pickPurpose: opt(token), trigger: opt(token), triggerSubject: opt(token), triggerPart: opt(count),
  triggerText: opt(text), triggerMessage: opt(object), triggerIncome: opt(count), defaultDecline: opt(bool),
  amountOffer: opt(shape({
    value: count, pay: opt(count), heading: opt(object), preview: opt(object),
    preferred: opt(bool), deliberate: opt(bool), replaces: opt(bool),
  })),
  mode: opt(v => text(v) || integer(v)),
  access: opt(oneOf('steal', 'leave', 'trash', 'ability')), accessSource: opt(text), accessUid: opt(token), answer: opt(bool),
  archives: opt(shape({ safe: bool, steal: opt(v => v === true), tools: list(shape({
    uid: token, id: card, action: oneOf('host', 'remove'), price: count, safe: bool, replace: bool, remaining: opt(ordinal),
  })) })),
  abilityIndex: opt(integer), deckPosition: opt(count), pickByTitle: opt(bool),
  fullBreakActivation: opt(bool), breakQuote: opt(shape(breakQuote)),
  gripPump: opt(ordinal), gripBreak: opt(shape({ ...breakQuote, cards: ordinal })),
  serverInstall: opt(shape({
    server: token, zone: oneOf('ice', 'root'), minimum: count,
    required: opt(list(token)), cost: opt(integer), costsByRemoval: opt(list(count, 513)), emptyCost: opt(count), inwardFrom: opt(token),
  })),
} satisfies Fields<Omit<Action, 'programTargets' | 'programInstall' | 'earlyAnswer' | 'keepTurnPass' | 'splitMask' | 'message' | 'terms' | 'abilityOrder' | 'costExplanation'>>)

const trace = { id: card, uid: token, base: integer, link: integer, corp: opt(integer), runner: opt(integer), runnerFirst: opt(bool), consequence: caption, consequenceMessage: opt(object) }
const damage = { type: damageType, amount: count, source: opt(card) }
const via = (...roles: string[]) => opt((v, budget) => budget.format !== replayFormatVersion && roles.includes(v as string))
const run = { server: token, sourceUid: opt(token), sourceId: opt(card), via: via('card', 'copy') }
const cardAccess = opt(shape({ id: card, from: opt(token), index: count, total: opt(count) }))
const outcome = opt(shape({ ...run, kind: oneOf('success', 'jack', 'stop', 'ice'), iceAhead: count }))
const piece = shape({ id: card, uid: token })
const replacement = (source: Rule) => opt(shape({ server: token, source, target: opt(token), total: opt(count) }))
const movement = { side, id: opt(card), uid: opt(token), zone: opt(token) }
const clickCost = (v: unknown) => pips(v) && Number(v) > 0
const event = (fields: Record<string, Rule>) => shape({
  kind: token, eventId: opt(validOpaqueId), at: count, offset: opt(count), cause: opt(validEffectCause), action: opt(validCardAction),
  ...(fields.source && { via: fields.sourceUid ? via('card', 'copy') : via('card') }), ...fields,
})
// Only an event's source can borrow its disclosed cause's exact card copy.
// The live run, targets and all expanded records require both fields.
function withSourceCopy(build: typeof shape, fields: Record<string, Rule>): Rule {
  const explicit = build({ ...fields, id: card, uid: token })
  const linked = build({ ...fields, id: expanded(card), uid: expanded(token), via: via('copy') })
  return (v, budget) => object(v) && (v.via === undefined ? explicit : linked)(v, budget)
}
const sourcePiece = withSourceCopy(shape, {})
const brokenRows = shape({ source: sourcePiece, ice: piece, indices: list(count), rowIds: opt(list(validOpaqueId)), live: count, full: bool })
const subroutineBreak: Rule = (v, budget) => {
  if (!brokenRows(v, budget)) return false
  const { rowIds, indices } = v as SubroutineBreak
  return !rowIds || (rowIds.length === indices.length && new Set(rowIds).size === rowIds.length)
}
const award = event({ side, id: card, uid: opt(token), from: opt(token), points: opt(integer) })
const simple = event({ side })
const transferShape = event({ side, id: opt(card), source: opt(card), handUid: opt(token), from: oneOf('hand', 'deck', 'discard', 'aside'),
  destination: oneOf('hand', 'deck', 'discard'), revealed: opt(v => v === true), revealAt: opt(ordinal), revealEvent: opt(validEventRef) })
const transfer: Rule = (v, budget) => object(v) && transferShape(v, budget) &&
  (v.id === undefined || (v.side === 'runner' && v.from === 'hand' && v.destination === 'discard'))
const psiBid = (n: unknown) => n === 0 || n === 1 || n === 2
const events = {
  effect: event({ cardPayment: opt(validCardPayment), type: oneOf(...effectTypes) }),
  score: award, steal: award, mulligan: simple,
  addToScore: event({ side, id: card, uid: token, from: opt(token), points: integer }),
  reveal: event({ side, source: opt(card), ids: opt(list(card)), from: opt(oneOf('deck', 'hand', 'discard', 'installed', 'aside')) }),
  aside: event({ side, from: opt(oneOf('deck')), ids: opt(list(card)) }),
  look: event({ side, deck: side, ids: list(card), revealed: opt(v => v === true) }),
  peek: shape({ kind: token, eventId: opt(validOpaqueId), at: count, offset: opt(count), side, deck: side, count: ordinal,
    cause: opt(shape({ kind: oneOf('rule'), rule: oneOf('look') })) }),
  shuffle: event({ side, source: opt(card), from: opt(oneOf('hand', 'discard')), count: opt(count) }),
  purge: event({ side, clickCost: opt(clickCost), removed: opt(list(shape({ uid: token, amount: count }))) }),
  iceSwap: event({ side, first: token, second: token }),
  play: event({ ...movement, id: card, grantedBy: opt(validCardAction), clickCost: opt(clickCost) }),
  resolve: event({ side, id: card, uid: token, owner: opt(ordinal), ownerEvent: opt(validEventRef), destination: oneOf('discard', 'removed') }),
  forfeit: event({ side, id: card, uid: opt(token), points: opt(integer) }),
  remove: event({ ...movement, from: opt(token) }),
  trash: event({ ...movement, cardPayment: opt(validCardPayment), from: opt(token), removed: opt(bool), destination: opt(oneOf('deck')), facedown: opt(bool), owner: opt(ordinal), role: opt(oneOf('cost', 'result')) }),
  sabotage: event({ side: oneOf('corp'), hq: count, rd: count, source: opt(card), ids: opt(list(card)) }),
  install: event({ ...movement, host: opt(token), handUid: opt(token), source: opt(card) }),
  return: event({ side, uid: token, destination: oneOf('hand', 'deck'), id: opt(card), handUid: opt(token), source: opt(card) }),
  recover: event({ side, source: opt(card), handUid: opt(token), revealed: opt(v => v === true) }),
  transfer,
  discard: event({ side, count }),
  draw: event({ side, count, source: opt(card), uids: opt(list(token)) }),
  damage: event({ ...damage, sourceUid: opt(token), formula: opt(shape({ base: count, bonus: count, reason: text })),
    lethal: bool, lost: list(shape({ id: card, uid: opt(token) })) }),
  prevent: withSourceCopy(event, { side, effect: caption, effectMessage: opt(object), intercept: opt(oneOf('endRun', 'encounter')),
    damage: opt(shape({ type: damageType, prevented: count, remaining: count })) }),
  psi: withSourceCopy(event, { corp: psiBid, runner: psiBid, effect: opt(text), effectMessage: opt(object) }),
  trace: withSourceCopy(event, { ...trace, corp: integer, runner: integer, success: bool }),
  successfulRun: event({ remote: bool, outcome }),
  order: event({ side }),
  turn: event({ side, turn: count }),
  run: event({
    side, outcome, replacedBy: opt(piece), start: opt(shape({ ...run, badPub: opt(count) })), blockedSteal: opt(card), bypass: opt(bool),
    redirect: opt(shape({ from: token, fromIceAhead: count, server: token, iceAhead: count })),
    replacement: replacement(sourcePiece),
    boost: opt(shape({ source: token, ice: token, from: integer, to: integer, matched: opt(integer), paymentAt: opt(ordinal) })),
    break: opt(subroutineBreak),
    access: cardAccess,
  }),
} satisfies Record<BoardEvent['kind'], Rule>

function byKind(variants: Record<string, Rule>, field = 'kind'): Rule {
  return (v, budget) => object(v) && typeof v[field] === 'string' && Object.hasOwn(variants, v[field]) && variants[v[field]](v, budget)
}
const balance = shape({ kind: token, side, before: integer, after: integer })
const resourceReasons = {
  unannounced: true, bank: true, movement: true, payment: true, legacy: true,
} satisfies Record<Extract<ResourceChange['owner'], string>, true>
const receipt = (fields: Record<string, Rule>) => shape({ kind: token, at: count, event: opt(validEventRef), action: opt(validCardAction), ...fields })
const slotReceipt = receipt({ uid: token })
const boardReceipt = byKind({
  price: receipt({ base: count, paid: count,
    parts: list(shape({ label: validMessageData, amount: nonzero })), extra: opt(validMessageData) }),
  rez: slotReceipt, derez: slotReceipt, boost: slotReceipt, flip: slotReceipt, resolve: slotReceipt, subtype: slotReceipt,
  move: receipt({ uid: token, host: opt(token), fromHand: opt(shape({ side, uid: token })) }),
  counter: receipt({ uid: token, counter: oneOf('power', 'virus', 'agenda', 'advancement', 'badPub'), amount: nonzero, initial: opt(v => v === true) }),
  clicks: receipt({ side, amount: nonzero }),
  clickCost: receipt({ side, amount: v => pips(v) && Number(v) < 0 }),
  mark: receipt({ server: token }),
  transfer: receipt({ side, eventAt: ordinal, offset: ordinal }),
} satisfies Record<BoardReceipt['kind'], Rule>)
const stat = (value: Rule, uid: Rule = token, fields: Record<string, Rule> = {}) =>
  shape({ stat: token, side, uid, from: value, to: value, cause: validEffectCause, action: opt(validCardAction), ...fields } satisfies Fields<StatChange>)
const subroutines = stat(list(validMessageData), token, { previousRows: opt(list(v => v === null || count(v))) })
function validRowChange(change: StatChange) {
  if (change.stat !== 'subroutines' || !change.previousRows) return true
  const slots = change.previousRows.filter(i => i !== null)
  return change.previousRows.length === change.to.length &&
    slots.every(i => i < change.from.length) && new Set(slots).size === slots.length
}
const missionState = shape({ id: token, progress: list(integer), targets: list(token) })
const playerStat = stat(integer, v => v === undefined)
const cardStat = stat(integer)
const statChange = byKind({
  handSize: playerStat, maxMemory: playerStat, goal: playerStat, points: playerStat,
  strength: cardStat, advancement: cardStat, suppression: cardStat, faceup: cardStat,
  mission: stat(missionState, v => v === undefined), iceTypes: stat(list(text)), subroutines,
} satisfies Record<StatChange['stat'], Rule>, 'stat')
const cascade = shape({
  event: opt(validEventRef), action: opt(validCardAction), seq: count, ice: piece, complete: bool, standalone: opt(bool), owner: opt(v => ordinal(v) || v === 'legacy'),
  rows: list(shape({
    label: caption, labelMessage: opt(object), status: oneOf('live', 'broken', 'resolving', 'fired', 'skipped'),
    prevented: opt(list(byKind({
      endRun: shape({ kind: token, source: card }),
      damage: shape({ kind: token, source: card, amount: count, type: damageType }),
    }))),
    effects: opt(list(byKind({
      credits: balance, tags: balance, endRun: shape({ kind: token }),
      damage: shape({ kind: token, type: damageType, amount: count }),
    }))),
  })),
})
const placement = shape({ uid: token, id: opt(card) })
const traversal = shape({ iceAhead: count, reached: bool, bypassed: opt(token) })
const viewShape = shape({
  side, active: side, decision: side, turn: count, phase: text, corp: player, runner: player, rig: faces,
  servers: list(shape({ id: token, marked: opt(bool), label: text, ice: faces, root: faces,
    persistentUpgrades: opt(list(card)) })),
  actions: list(action, 4096), log: expanded(list(text, 1024)), logMessages: opt(list(object, 1024)), logCount: opt(count),
  eventCount: opt(count), events: opt(list(byKind(events), 2048)),
  responses: opt(list(action, 4096)), responding: opt(side),
  centralRuns: opt(list(oneOf('hq', 'rd', 'archives'), 3)),
  successfulRun: opt(v => v === true),
  lastSuccessfulRun: opt(v => v === true),
  puzzleApproach: opt(count),
  decklist: opt(dictionary(card, count)), prompt: opt(text), promptMessage: opt(object), focus: opt(face), traceBid: opt(shape(trace)),
  pickGroup: opt(shape({ minimum: opt(count), commit: caption, commitMessage: opt(object), distinct: opt(bool),
    remainder: opt(text), remainderMessage: opt(object) })),
  pickHint: opt(text), pickHintMessage: opt(object),
  pickSteps: opt(list(shape({ zone: caption, zoneMessage: opt(object), task: caption, taskMessage: opt(object), id: opt(card) }), 32)),
  incomingDamage: opt(shape({ ...damage, prevented: count })),
  funding: opt(shape({
    cost: count, reason: caption, reasonMessage: opt(object), restriction: opt(oneOf('stealth', 'locked')),
    warning: opt(card),
    sources: list(shape({ kind: oneOf('card', 'run', 'pool'), uid: opt(token), total: count,
      assigned: opt(count), suggested: opt(count), rewards: opt(list(card)), forfeitsReward: opt(card),
      recurring: opt(bool), stealth: opt(bool), trashOnEmpty: opt(bool) })),
  })),
  psiBid: opt(shape({ id: card, uid: token, copiedFrom: opt(card), available: opt(shape({ corp: count, runner: count })),
    limit: opt(count), poolLocked: opt(bool), match: caption, differ: caption, matchMessage: opt(object), differMessage: opt(object) })),
  pause: opt(shape({ reason: oneOf('held', 'always', 'able', 'board', 'ability'), key: opt(text) })),
  pickProgress: opt(shape({ picked: list(text), limit: count, orderedPrints: opt(list(card)) })),
  effectChoices: opt(shape({ step: count, limit: opt(count),
    rows: list(shape({ mode: text, label: caption, labelMessage: opt(object), taken: count, warning: opt(text), warningMessage: opt(object) }), 16),
  })),
  accessing: cardAccess,
  priorAccess: opt(shape({ id: card, index: count, summary: caption, summaryMessage: opt(object) })),
  choices: opt(list(shape({ source: token, id: card, card: opt(token), leavesAtRunEnd: opt(v => v === true), server: opt(token), value: opt(text), valueMessage: opt(object), effect: caption, effectMessage: opt(object) }))),
  reaction: opt(shape({ ordering: opt(bool), source: opt(card), parent: opt(card), pending: opt(list(card)),
    order: opt(shape({ cards: list(token), previous: bool, added: list(token), changed: list(token), missing: count })),
    queued: opt(list(shape({ id: card, uid: token, subject: opt(card) }))),
  })),
  runSource: opt(shape({ id: card, uid: token, virusAccess: opt(count) })),
  run: opt(shape({ server: token, phase: text, position: integer, credits: opt(integer), replacement: replacement(piece),
    noSpend: opt(bool), noAccess: opt(bool), noSteal: opt(bool),
    ice: opt(token), temporaryIce: opt(face), preventedStop: opt(bool), traversal: opt((v, budget) => v === null || traversal(v, budget)) })),
  holding: opt(bool), manualFunding: opt(bool), manualWindows: opt(bool),
  stops: opt(dictionary(token, oneOf('smart', 'able', 'always', 'pass'))), window: opt(token),
  mission: opt(missionState),
  puzzleCount: opt(count),
  heist: opt(shape({
    boardCards: opt(v => v === true),
    systemTarget: opt(shape({ id: card, lane: oneOf('remote1', 'hq', 'rd', 'archives'),
      status: oneOf('installed', 'stolen', 'scored', 'archives', 'removed', 'unknown') })),
    edition: opt(count), pushDeadline: opt(count), projectAdvancement: opt(count),
    systems: opt(shape({
      runner: list(oneOf(...systemIds), 3), corp: list(oneOf(...systemIds), 4),
      used: list(oneOf(...systemIds), 4), expressServer: opt(token), repeatTargets: opt(list(oneOf('hq', 'rd'), 2)),
      probe: opt(shape({ id: card, installed: bool, live: bool })),
      endCredits: opt(dictionary(oneOf(...systemIds), count)),
    } satisfies Fields<SystemView>)),
    job: oneOf(...prepJobs, ...landmarks, 'hq'), progress: count, targets: list(token),
    contract: opt(oneOf(...contactIds)), payload: opt(oneOf('sell', 'publish')),
    project: opt(oneOf('remote1', 'archives', 'stolen', 'scored', 'unknown')),
    pushing: bool, bonus: bool, intel: list(card),
    plan: opt(oneOf(...Object.keys(corpPlans))),
    ice: opt(oneOf('barrier', 'code gate', 'sentry')),
    scouts: opt(dictionary(oneOf('hq', 'rd'), (v, budget) => v === null || card(v, budget))),
    scouted: opt(list(oneOf('hq', 'rd'), 2)),
    centralRuns: opt(list(oneOf('hq', 'rd', 'archives'), 3)),
  } satisfies Fields<HeistView>)),
  breakActivations: opt(list(shape({ request: validOpaqueId, activation: validOpaqueId }))),
  receipts: opt(v => v === true), boardReceipts: opt(list(boardReceipt)), statChanges: opt(list(statChange)),
  archivesRevealed: opt(list(shape({ uid: token, id: card }))),
  resources: opt(list(shape({
    transactionId: opt(validOpaqueId),
    owner: opt(v => ordinal(v) || (typeof v === 'string' && Object.hasOwn(resourceReasons, v))),
    cause: opt(validEffectCause), action: opt(validCardAction),
    activation: opt(oneOf('boost', 'break', 'refund', 'credit', 'system')), fundingAt: opt(ordinal), fundingEvent: opt(validEventRef),
    side, kind: oneOf('credits', 'runCredits', 'storedCredits', 'tags', 'badPub'), amount: integer, source: caption,
    sourceId: opt(card), sourceUid: opt(token), bank: opt(text), sourceMessage: opt(object), bankMessage: opt(object),
    reason: opt(oneOf('paid', 'expired')), bankUid: opt(token), identity: opt(card),
    via: via('card', 'copy', 'identity', 'bank'),
  } satisfies Fields<ResourceChange> & { via: Rule }))),
  clickChanges: opt(list(shape({ side, before: pips, amount: pips, source: opt(shape({ uid: token, id: card })) }))),
  advancements: opt(list(shape({ uid: token, amount: count, source: opt((v, budget) => v === 'pool' || placement(v, budget)) }))),
  cascades: opt(list(cascade)), agendaWin: opt(shape({ source: card, from: opt(token), previous: integer, at: opt(ordinal), event: opt(validEventRef), deepDive: opt(v => v === 1 || v === 2) })),
  resultCause: opt(validEffectCause), resultAction: opt(validCardAction), failedDraw: opt(count), winner: opt(oneOf('corp', 'runner', 'draw')), winCondition: opt(oneOf(...Object.keys(winLabels))), reason: opt(text),
  flatline: opt(byKind({
    damage: shape({ kind: token, ...damage, grip: count, tags: count }),
    handSize: shape({ kind: token, limit: integer }),
  })),
} satisfies Fields<Omit<View, 'naming' | 'archivesQuote' | 'splitEffects' | 'splitGroupA' | 'unavailable' | 'nextUnavailable' | 'prohibitedRuns' | 'programInstall' | 'reviewPrograms' | 'prepare' | 'prepared' | 'turnPasses' | 'nextActions' | 'nextAction' | 'movementChoice' | 'earlyChoice' | 'interchangeable'>>)

// The event tail and caption window expire independently. Older recordings
// carry a captioned event's cause only on its line.
type Stream = ReturnType<typeof eventStream>

function validCauses(v: View, stream?: Stream) {
  const { logMessages, logCount, eventCount, events, resources, statChanges, boardReceipts,
    cascades, agendaWin, winner, resultAction, resultCause, side, corp, runner } = v
  if ((winner === 'draw') !== (v.winCondition === 'simultaneousPoints')) return false
  if (winner === 'draw' && (v.phase !== 'finished' || agendaWin)) return false
  const end = logCount ?? 0
  const start = end - (logMessages?.length ?? 0)
  const size = events?.length ?? 0
  if (v.breakActivations) {
    // A payment belongs to one request. Permit a repeated observation of
    // the same link across frames, never a reassignment or a chain.
    const owners = stream?.breakRequests ?? new Map<string, string>()
    const frame = new Set<string>()
    for (const { activation, request } of v.breakActivations) {
      if (frame.has(activation) || (owners.get(request) ?? request) !== request ||
          (owners.get(activation) ?? request) !== request) return false
      frame.add(activation)
      owners.set(request, request)
      owners.set(activation, request)
    }
  }
  if (resources?.some(r => r.transactionId !== undefined)) {
    const legs = new Set<string>()
    for (const { transactionId } of resources) {
      if (!transactionId || legs.has(transactionId)) return false
      legs.add(transactionId)
    }
  }
  if (eventCount !== undefined && eventCount < size) return false
  const first = events?.[0]
  const expired = (at: number) => {
    if (eventCount === undefined) return at <= start
    // The first counted tail can inherit an older, already clipped window.
    if (eventCount === size && at > start) return false
    return !first || at < first.at || (at === first.at && !!first.offset)
  }
  const last = eventCount ?? 0
  // IDs carry no order. The suffix gives each retained event its position
  // for validation only. Expired links can remain in a clipped window, but
  // a complete window must contain every referenced event.
  const positions = new Map<EventId, number>()
  if (events) for (const [i, { eventId }] of events.entries()) {
    if (eventId === undefined) continue
    if (eventCount === undefined || positions.has(eventId)) return false
    positions.set(eventId, last - size + i + 1)
  }
  if (positions.size && positions.size !== size) return false
  // Resolve opaque links from one frame-local index, even for heavily
  // chained reports. Captions can only cite events they have already seen.
  const target = (ref?: EventRef) => {
    if (typeof ref !== 'string') return eventByRef(v, ref)
    const position = positions.get(ref)
    if (position !== undefined) return events![position - last + size - 1]
    return stream?.get(ref)?.event
  }
  const validLink = (ref: EventRef | undefined, through = last, caption = end): boolean => {
    if (ref === undefined) return true
    if (typeof ref === 'number') return !positions.size && ref <= through
    if (size && !positions.size) return false
    const position = positions.get(ref)
    if (position !== undefined) return position <= through && events![position - last + size - 1].at <= caption
    const earlier = stream?.get(ref)
    if (earlier) return earlier.position <= through && earlier.event.at <= caption
    // A clipped recording may start after this fact. An otherwise complete
    // history cannot cite an invented ID just because its current tail slid.
    return last > (stream?.size ?? size) && (!stream || stream.clipped(ref, Math.min(through, last - size), caption))
  }
  if (agendaWin?.event !== undefined) {
    if (!winner || !validLink(agendaWin.event) || (agendaWin.at ?? 0) > end) return false
    if (resultCause?.kind === 'event' && resultCause.event !== agendaWin.event) return false
    const e = target(agendaWin.event)
    if (e && ((e.kind !== 'score' && e.kind !== 'steal') || e.side !== winner || e.id !== agendaWin.source))
      return false
  } else if (agendaWin?.at !== undefined) {
    if (!winner || agendaWin.at > end) return false
    const clipped = eventCount !== undefined && expired(agendaWin.at)
    if (!clipped && !events?.some(e => e.at === agendaWin.at && (e.kind === 'score' || e.kind === 'steal') &&
        e.side === winner && e.id === agendaWin.source)) return false
  }
  const linked = (cause: EffectCause, through: number, throughEvent?: number): boolean => {
    // A silent event can share its parent's caption position, even at zero.
    // Check its own strict prefix instead of imposing an order on captions.
    const caption = throughEvent === undefined ? through : end
    if (cause.kind === 'event') return validLink(cause.event, throughEvent, caption)
    if (cause.kind === 'entry') return !positions.size && cause.at <= through
    if (cause.kind === 'sources') return cause.sources.every(source => linked(source, through, throughEvent))
    if (cause.kind !== 'card') return true
    if (positions.size && cause.playAt !== undefined) return false
    if (cause.playEvent !== undefined) {
      if (!validLink(cause.playEvent, throughEvent, caption) || (cause.playAt !== undefined && cause.playAt > through)) return false
      const e = target(cause.playEvent)
      return !e || (e.kind === 'play' && e.id === cause.id && e.uid === cause.uid)
    }
    if (cause.playAt === undefined) return true
    // The owner may have expired. If still visible it must be the
    // announced play of this copy, not an adjacent private action.
    return cause.playAt <= through && (expired(cause.playAt) || !!events?.some(e =>
      e.at === cause.playAt && e.kind === 'play' && e.id === cause.id && e.uid === cause.uid))
  }
  const eventLinks = (e: BoardEvent, i: number) => {
    const before = last - size + i
    if (e.eventId && logCount !== undefined && e.at > logCount) return false
    if (e.kind === 'effect' && eventCount === undefined) return false
    if (e.kind === 'resolve' && !validLink(e.ownerEvent, before)) return false
    if (e.eventId && e.kind === 'transfer' && e.revealed && !e.revealEvent) return false
    if (e.kind === 'transfer' && e.revealEvent !== undefined) {
      if (!e.revealed || !validLink(e.revealEvent, before)) return false
      const reveal = target(e.revealEvent)
      if (reveal && (reveal.kind !== 'reveal' || reveal.ids?.length !== 1)) return false
    }
    return !e.cause || ((!!e.offset || eventCount !== undefined) && e.at <= end &&
      linked(e.cause, e.offset ? e.at : e.at - 1, before))
  }
  // A public action can outlast every caption in this window. Its key
  // always names one invocation, never a handle in either private hand.
  const seen = stream?.actions ?? new Map<string, CardAction>()
  const consistent = (action?: CardAction, cause?: EffectCause) => {
    if (!action) return true
    // A concealed parent may grant a public play with its own action.
    if (cause?.kind === 'hidden' && action.kind !== 'play') return false
    if (corp.hand.some(c => c.uid === action.uid) || runner.hand.some(c => c.uid === action.uid)) return false
    const prior = seen.get(action.key)
    if (prior) return prior.kind === action.kind && prior.id === action.id && prior.uid === action.uid
    seen.set(action.key, action)
    return true
  }
  return (!resultAction || (!!winner && consistent(resultAction, resultCause))) &&
    (!resultCause || (!!winner && linked(resultCause, end))) &&
    !logMessages?.some(({ cause, action }, i) =>
      (action !== undefined && (!validCardAction(action) || !consistent(action, cause))) ||
      (cause !== undefined && (!validEffectCause(cause) || !linked(cause, start + i)))) &&
    !events?.some((e, i) => !eventLinks(e, i) || !consistent(e.action, e.cause) ||
      (e.kind === 'look' && ((e.side !== side && !(corp.deckOrder && runner.deckOrder)) ||
        e.ids.some(id => cards[id]?.side !== e.deck))) ||
      (e.kind === 'play' && e.grantedBy && (!e.action || e.cause?.kind === 'hidden' ||
        e.grantedBy.key === e.action.key || !consistent(e.grantedBy))) ||
      (e.action && e.kind === 'play' && (e.action.kind !== 'play' || e.action.id !== e.id || e.action.uid !== e.uid))) &&
    !boardReceipts?.some(r => (!r.at && !r.event) || !validLink(r.event) || !consistent(r.action)) &&
    !cascades?.some(c => !validLink(c.event) || !consistent(c.action)) &&
    !statChanges?.some(c => !validRowChange(c) || !consistent(c.action, c.cause) || !linked(c.cause, end)) &&
    !resources?.some(({ cause, owner, action, fundingEvent }) => {
      if (!consistent(action, cause) || !validLink(fundingEvent)) return true
      const funding = target(fundingEvent)
      if (funding && (funding.kind !== 'effect' || funding.type !== 'funding')) return true
      if (!cause) return false
      // A resumed payment can still name an unnumbered, pre-upgrade owner.
      if (typeof owner === 'number' && cause.kind !== 'event' && !(cause.kind === 'entry' && cause.at === owner))
        return true
      return !linked(cause, end)
    })
}

// A resumed instruction may belong to a line before the rolling window.
// Reject future lines, and missing owners on boards declaring full receipts.
export function view(value: unknown, budget: Budget, stream?: Stream) {
  if (!viewShape(value, budget) || (stream && !stream.accept(value as View)) || !validCauses(value as View, stream)) return false
  const { receipts, logCount, resources, cascades, boardReceipts, events } = value as View
  const visible = (at: number) => logCount !== undefined && at <= logCount
  const owned = (owner: string | number | undefined, numbered: boolean) =>
    typeof owner === 'number' ? visible(owner) : owner !== undefined || numbered || !receipts
  return (!receipts || logCount !== undefined) &&
    !events?.some(e => {
      if (e.kind === 'transfer' && e.revealAt !== undefined) return !e.revealed || e.revealAt > e.at || !visible(e.revealAt)
      if (e.kind === 'resolve' && e.owner !== undefined) return !e.offset || e.owner > e.at || !visible(e.owner)
      if (e.kind === 'trash') {
        if (e.removed && e.destination) return true
        const owner = budget.format === replayFormatVersion || e.cause?.kind === 'event' ? e.owner : trashOwner(value as View, e)
        return owner === undefined ? !!e.role && e.cause?.kind !== 'event' : !e.role || owner >= e.at || !visible(e.at)
      }
      if (e.kind === 'run' && e.boost?.paymentAt !== undefined) return e.boost.paymentAt > e.at || !visible(e.boost.paymentAt)
      return false
    }) &&
    !resources?.some(r => !owned(r.owner, r.cause?.kind === 'event') || (r.fundingAt !== undefined && !visible(r.fundingAt))) &&
    !cascades?.some(c => !owned(c.owner, !!c.event)) && !boardReceipts?.some(r =>
      !visible(r.at) || (r.kind === 'transfer' && (r.eventAt < r.at || !visible(r.eventAt))))
}

export const legacyEnvelope = shape({
  formatVersion: opt(count), version: text, perspective: oneOf('corp', 'runner', 'omni'), branch: count,
  deckFormats: opt(shape({ corp: text, runner: text })),
  cardAnimations: opt(object),
  printings: opt(object),
  views: Array.isArray, decisions: expanded(list(text, 30_000)), decisionMessages: opt(list(object, 30_000)), cardBacks: opt(shape({ corp: text, runner: text })),
} satisfies Fields<Omit<Tape, 'moves' | 'recordedAt'>>)

// Historical server positions may exceed download limits or include a retired
// card. The caller supplies a fresh, audience-filtered projection.
export function checkStoredBoard(board: unknown) {
  if (!viewShape(board, { depth: 0, remaining: Infinity, format: playbackVersion, stored: true }) ||
      !validCauses(board as View))
    throw Error('Invalid stored board')
}
