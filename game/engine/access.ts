import { preventsDamageCost } from './requirements.ts'
import { additionalCost } from './actionTerms.ts'
import { nativeAccess } from './native.ts'
import {
  advance, archivesSafety, centralAccess, mandatory, nativeOrder, nativePool, outcome,
  quota, stealTerms, trashTerms, type AccessKind,
} from './nativeAccess.ts'
import { ask, abilityFlow, reply, domainQuestion, mechanic, positionAt } from './effects.ts'
import { cards } from '../catalog.ts'
import { catalogKey, opaque, cardName, english, joinMessages, labeled, msg, serverName, type Message } from './messages.ts'
import * as L from './logMessages.ts'
import { promptFields, hintFields, choiceValue, sourcePiece, registry, type Decision, type Flow, type Game, type ModifierObserver, type Site, type Piece, type Option } from './api.ts'
import { ruleOrigin, type ActionOrigin } from './logOrigin.ts'
import type { Access, Match } from './match.ts'
import type { ArchivesOffer, UnavailableAction, View } from '../types.ts'
import { poolAfter } from './payments.ts'
import { def, modifierSources, programLocked } from './pieces.ts'
import { accessCardDisplay } from './projection.ts'
import { interchangeableOrder } from './interchangeable.ts'
import { declineFaceupDiscards, declinedInArchives, declineRestOption, declineTiming } from './declineRest.ts'

export type BreachStep = {
  breach: Breach
  index: number
  total?: number
  automaticCount?: number
  countOther: boolean
}

// Access text can operate on inactive cards. Match the printed restriction
// here both when previewing a public candidate and when resolving its access.
export function accessAbility(g: Match, p: Piece) {
  const d = g.abilitiesOf(p)
  return d.access && d.when?.access?.(g, p, p) !== false ? d.access : undefined
}

function archivesObservers(g: Match) {
  return g.activeCards().filter(t => {
    const d = def(t)
    return d.on?.beforeArchivesAccess || d.on?.access || d.nonTrashAccess
  })
}

function beforeArchivesAccess(g: Match, tool: Piece, p: Piece) {
  const d = def(tool)
  return d.on?.beforeArchivesAccess && !declinedInArchives(g, tool, p, 'beforeArchivesAccess') &&
    d.when?.beforeArchivesAccess?.(g, tool, p) !== false
}

function optionalArchivesAbility(g: Match, tool: Piece, p: Piece) {
  const d = def(tool)
  return d.nonTrashAccess && !declinedInArchives(g, tool, p) && d.accessAbilities?.(g, tool, p).some(o => o.exec)
}

function accessTrigger(g: Match, tool: Piece, p: Piece) {
  const d = def(tool)
  return d.on?.access && !declinedInArchives(g, tool, p) && d.when?.access?.(g, tool, p) !== false
}

// Smart may offer a single yes/no question on the first of several
// interchangeable copies. Do not promise a physical copy it cannot reach.
function selectableTriggers(g: Match, target: Piece, cards: Piece[], trigger: string) {
  if (cards.length < 2 || !cards.every(c => c.id === cards[0].id)) return cards
  const options: Option[] = cards.map(c => ({
    kind: 'choice', trigger, card: c.uid, [sourcePiece]: c, ...labeled(cardName(c)),
  }))
  return interchangeableOrder(g, { side: 'runner', phase: 'choice', orderSubject: target, options })
    ? cards.slice(0, 1) : cards
}

// Quotes describe only the next known choice. Actual costs and timing
// still come from the ordinary trigger and access menus.
export function archivesOffer(g: Match, p: Piece, observers = archivesObservers(g)): ArchivesOffer | undefined {
  if (p.zone !== 'discard' || !p.faceup || p.owner !== 'corp') return
  const tools: ArchivesOffer['tools'] = []
  const before = observers.filter(c => beforeArchivesAccess(g, c, p))
  const after = observers.filter(c => accessTrigger(g, c, p) && !def(c).recordsAccess)
  const known = (c: Piece) => c.owner === 'runner' && c.faceup && !programLocked(g, c, true) &&
    !!def(c).declineRest?.quick?.question
  const replaceSafe = before.every(known)
  const bypass = g.runner.identity.marks['removeOnAccess:' + p.id] ||
    (p.card.type === 'agenda' && g.run?.freeStealTitles?.has(p.id))
  const facts = {
    knownBefore: replaceSafe, bypass: !!bypass, access: !!accessAbility(g, p), knownAfter: after.every(known),
    observesEnd: g.observes('accessEnd', p), unknownTool: false, agenda: p.card.type === 'agenda',
  }
  for (const c of observers) {
    const d = def(c)
    if (!d.nonTrashAccess || c.owner !== 'runner' || bypass || programLocked(g, c, true) || declinedInArchives(g, c, p)) continue
    const choices = d.accessAbilities?.(g, c, p).filter(a => a.exec)
    if (!choices?.length) continue
    const quote = d.declineRest?.quick, a = choices[0]
    if (!quote || !c.faceup || choices.length !== 1 || a.pickPurpose !== 'host' || a.creditCost == null) {
      facts.unknownTool = true
      continue
    }
    tools.push({ uid: c.uid, id: c.id, action: quote.action, price: a.creditCost, replace: false, safe: true })
  }
  const { toolSafe: accessSafe, safe } = archivesSafety(facts)
  for (const t of tools) t.safe = accessSafe
  for (const replace of [true, false]) {
    if (!replace && bypass) continue
    const sources = replace ? before : after
    if (!sources.length || !sources.every(known)) continue
    for (const c of selectableTriggers(g, p, sources, replace ? 'beforeArchivesAccess' : 'access')) {
      const { action } = def(c).declineRest!.quick!
      tools.push({ uid: c.uid, id: c.id, action, price: 0, replace, safe: replace ? replaceSafe : accessSafe })
    }
  }
  if (!accessSafe || !facts.agenda) return { safe, tools }
  const steal = stealOptions(g, p, [])
  const preview = archivesSafety(facts, {
    single: steal.length === 1 && steal[0].access === 'steal', fee: steal[0].creditCost ?? -1,
    effect: !!(def(p).steal || def(p).on?.steal), observed: g.observes('steal', p),
  })
  return preview.steal ? { safe: true, steal: true, tools } : { safe: false, tools }
}

function observedAccess(g: Match, p: Piece, observers: Piece[], ignoreRecords = false) {
  return observers.some(t => {
    const d = def(t)
    return beforeArchivesAccess(g, t, p) ||
      (!(ignoreRecords && d.recordsAccess) && accessTrigger(g, t, p)) ||
      optionalArchivesAbility(g, t, p)
  })
}

// A card added to Archives mid-breach may still be facedown. Never consult
// its text or costs before it is chosen. A host or replacement can make even
// a plain operation a meaningful choice.
function needsAccessOrder(g: Match, p: Piece, observers: Piece[]) {
  if (!p.faceup || accessAbility(g, p) || observedAccess(g, p, observers)) return true
  if (p.card.type !== 'agenda') return false
  return g.run?.freeStealTitles?.has(p.id) || stealOptions(g, p, []).some(o => o.exec)
}

// Run each access normally for dormant effects and observers that record
// titles. Auto-order only if no remaining access can change another.
function independentAccess(g: Match, p: Piece, observers: Piece[]) {
  if (p.zone !== 'discard' || !p.faceup || p.card.type === 'agenda') return false
  if (observedAccess(g, p, observers, true)) return false
  const effect = accessAbility(g, p)
  if (!effect) return true
  const hint = effect.order
  return (typeof hint === 'function' ? hint(g, p, p) : hint) === 'dormant'
}

export function* breachCards(g: Match, server: string, followUp = false, origin?: ActionOrigin): Flow {
  const r = g.run!,
    site = g.servers.find((s) => s.id === server)
  if (!site) return
  if (followUp) g.transcript.from(L.run(L.text('Breach {servers}', { servers: L.server(site) }), ...g.attribution()), origin ?? ruleOrigin('access'))
  r.phase = 'breach'
  r.flags['breach:' + server] = 1
  g.flags['breach:' + server] = (g.flags['breach:' + server] || 0) + 1
  g.heistEffects?.breach(g, server)
  const mainBonus = server === 'hq' || server === 'rd' ? g.flags.nextMainAccess ?? 0 : 0
  if (mainBonus) {
    r.extra += mainBonus
    delete g.flags.nextMainAccess
  }
  return yield* breachTiming.resolve({ g, site, origin, event: 'breach' }, g.emit('breach'))
}

type Breaching = { g: Match; site: Site; origin?: ActionOrigin }
type Breach = Breaching & {
  remaining: number; start: number; visited: Set<string>; priorAccess?: PriorAccess
  // A breach already in progress on release 183 can require individual accesses.
  individualOrder?: boolean
}

type BreachProgress = (Breaching & { event: 'breach' | 'accessCount' }) | Breach

// Count accesses before limiting them to the number of cards available.
// A replacement uses this same quota without recording modifier receipts.
export function accessQuota(g: Game, server: string, contribute?: ModifierObserver) {
  const r = g.run!, key = 'access:' + server
  return quota(g.flags[key] ?? 0, r.extra, r.flags[key] ?? 0, g.mod('access', undefined, 'runner', contribute))
}

const breachTiming = mechanic('breach', function* (data: BreachProgress): Flow {
  if ('visited' in data) return yield* nextAccess(data)
  const { g, site, event, origin } = data
  if (event === 'breach') return yield* breachTiming.resolve({ g, site, origin, event: 'accessCount' }, g.emit('accessCount'))
  const server = site.id
  const r = g.run!
  // Explicit grants already have receipts. Passive allowances only apply
  // when the central access count is determined, never in previews.
  const n = accessQuota(g, server, (source, amount, label) => {
    if (!r.ended && amount > 0 && (server === 'hq' || server === 'rd'))
      g.transcript.from(L.run(L.extraAccess(amount), ...(label ? [label] : g.resources.attribution(source))),
        label ? ruleOrigin('access') : g.resources.originOf(source))
  })
  const start = r.accessed
  const breach: Breach = { g, site, origin, remaining: r.flags.skipHQCards ? 0 : n, start, visited: new Set() }
  delete r.flags.skipHQCards
  if (server === 'archives') {
    g.flags.archivesFlipped = g.transcript.turnArchives()
    if (g.flags.archivesFlipped) {
      g.disclose()
      return yield* breachTiming.resolve(breach, g.emit('archivesFlipped'))
    }
  }
  return yield* nextAccess(breach)
}, (child, state) => child.event === ('event' in state ? state.event : 'archivesFlipped'))

function continuingArchivesPicks(g: Match) {
  const picked = g.run!.flags.archivesPicks
  return !!picked && picked === g.flags['breach:archives']
}

// The pool contains only opaque slots. Inspect card text and access
// abilities after the current run, breach and per-copy filters apply.
function accessPool(breach: Breach, limited: Piece | undefined, restored: boolean) {
  const { g, site, remaining, individualOrder, visited } = breach
  const r = g.run!, server = site.id
  const archives = server === 'archives'
  const pile = archives ? g.corp.discard : remaining <= 0 ? [] :
    server === 'hq' ? g.corp.hand : server === 'rd' ? g.corp.deck : []
  if (nativeAccess) return nativePool(breach, limited, restored, pile, archives && continuingArchivesPicks(g))
  const flexible = !r.flags.accessPenalty && !restored && !limited && !r.flags.accessLimit && !r.flags.singleAccess
  const smart = archives && flexible && !individualOrder && !g.manualTiming('runner')
  const legacy = flexible && !!individualOrder && !g.manualWindows.runner
  const newCard = (p: Piece) =>
    !(r.flags.noAccess || r.flags.singleAccess && r.accessed) &&
    !visited.has(p.uid + ':' + p.zone) &&
    !g.flags['skipAccess:' + p.uid] &&
    !r.flags['skip:' + p.uid] &&
    r.flags['excluded:' + p.uid] !== g.flags['breach:' + server] &&
    (!r.flags.onlyAccess || !!r.flags['only:' + p.uid]) &&
    (!limited || !r.flags.othersAccessed || limited.uid === p.uid)
  const visible = r.flags.skipRoot ? [] : site.root.filter(p => newCard(p) && !(p.rezzed && def(p).noAccess))
  return { visible, eligible: pile.filter(newCard), smart, legacy, keepPicks: smart && continuingArchivesPicks(g) }
}

function accessCandidates(breach: Breach, excluded?: Set<string>) {
  const { g, site, remaining: n } = breach
  const r = g.run!, server = site.id
  const limited = modifierSources(g, 'oneOtherAccess', 'corp').find(t => def(t).mod?.oneOtherAccess?.(g, t))
  const { visible, eligible, smart, legacy, keepPicks } = accessPool(breach, limited, !!excluded)
  const automatic: Piece[] = []
  let independent = false, shortcuts = false
  if (server === 'archives') {
    const observers = smart ? archivesObservers(g) : []
    shortcuts = keepPicks || observers.some(t => {
      const timing = declineTiming(g, t)
      return timing === 'access' || timing === 'beforeArchivesAccess'
    })
    for (const p of eligible) {
      if (excluded ? excluded.has(p.uid) : smart && !needsAccessOrder(g, p, observers)) automatic.push(p)
      else visible.push(p)
    }
    independent = smart && (visible.length > 1 || keepPicks) && visible.every(p => independentAccess(g, p, observers))
  }
  if (legacy && visible.length &&
      visible.every(p => p.faceup && p.zone === 'discard' && p.card.type !== 'agenda' && !def(p).access) &&
      !archivesObservers(g).length) {
    automatic.push(...visible)
    visible.length = 0
  }
  const hidden = server === 'archives' ? [] : eligible
  if (server === 'rd' && g.mod('accessBottom')) hidden.reverse()
  const candidates = { breach, visible, hidden, limited, shortcuts, automatic }
  if (nativeAccess) return { ...candidates, ...nativeOrder(breach, visible, hidden, !!limited, independent, keepPicks) }
  const accessed = r.accessed - breach.start
  // A reduction applies to the whole breach. Keep every eligible root and
  // pile choice available until only the skipped cards remain.
  const left = Math.max(0, visible.length + Math.min(hidden.length, Math.max(n, 0)) - (r.flags.accessPenalty || 0))
  if (!left && r.flags.accessPenalty) visible.length = hidden.length = 0
  const total = limited || r.flags.accessLimit || r.flags.singleAccess ? undefined
    : accessed + left
  const lastPick = keepPicks && visible[0]?.zone === 'discard' && visible[0].faceup
  const prompt = !independent && (visible.length + Number(!!hidden.length) > 1 || lastPick)
  const next = !hidden.length && !visible.length ? 'remaining' : prompt ? 'order' : 'take'
  return { ...candidates, accessed, total, next }
}

function* nextAccess(breach: Breach): Flow {
  const { g, site: { id: server } } = breach
  const r = g.run!
  if (r.ended) return
  const order = accessCandidates(breach)
  const { next, automatic, total } = order
  // Keep the uninteresting cards available until all other accesses
  // finish. An earlier choice can enable a tool or change a steal cost.
  if (next === 'remaining') return yield* remainingArchives({ g, server, origin: breach.origin, remaining: automatic, count: automatic.length })
  // Only the count is public. A private R&D access (or an order
  // choice before it) must never project a card to the other seat.
  if (r.replacement?.target === server && r.replacement.total !== total)
    r.replacement = Object.freeze({ ...r.replacement, total })
  // A final public discard can still offer a steal, host or replacement.
  // Keep those actions together if this breach already offered Quick picks.
  if (next === 'order') {
    // Preserve the automatic Archives partition. Reopening an order must
    // not reapply timing policy or copy either central pile into the save.
    const pending = { breach, automatic: automatic.length ? automatic.map(p => p.uid) : undefined }
    // Older pending orders keep their exact offer and keys on recovery.
    if (order.shortcuts) r.flags.archivesShortcuts = g.cardPoolVersion >= 7 ? 3 : 2
    return yield* chooseOrder(pending)
  }
  return yield* takeAccess(order, 0)
}

type ArchivesBatch = { g: Match; server: string; origin?: ActionOrigin; remaining: Piece[]; count: number }
function* remainingArchives(batch: ArchivesBatch): Flow {
  const { g, server, remaining, count } = batch
  while (remaining.length) {
    const p = remaining.shift()!
    g.noteAccess(p, server)
    if (p.card.type === 'agenda' && !automaticAccess(g, p)) return yield* chooseAccess({ g, p, batch })
  }
  if (count) g.report(
    { kind: 'run', side: 'runner' },
    L.run(L.text(count === 1 ? 'Access {n} remaining card in {server}' : 'Access {n} remaining cards in {server}',
      { n: count, server: L.msg('Archives') })),
    undefined, undefined, batch.origin ?? ruleOrigin('access'),
  )
}

type AccessOrder = { breach: Breach; automatic?: string[] }
function offeredAccess({ breach, automatic }: AccessOrder) {
  return accessCandidates(breach, new Set(automatic))
}

// Spending the last tool can return a plain discard to Smart's automatic
// tail. It will still count. Never step past an observer that might care
// which card was accessed first, a steal reaction or a scenario objective.
export function deferredArchives(order: Decision, card: Piece) {
  if (card.zone !== 'discard' || !card.faceup || card.card.type === 'agenda') return false
  const pos = positionAt(order)
  if (pos.choice.choose !== 'access-order') return false
  const { breach } = pos.selection as AccessOrder
  const { g } = breach
  if (!g.groupSources('runner') || g.observes('steal') || g.observes('accessEnd', card) ||
      archivesObservers(g).some(t => !def(t).declineRest?.quick)) return false
  return accessCandidates(breach).automatic.includes(card)
}

function automaticHint(count?: number) {
  return !count ? undefined : count === 1 ? msg('{0} other card resolves automatically.', 1)
    : msg('{0} other cards resolve automatically.', count)
}

// Root cards have public board slots even while unrezzed. Central
// contents have neither a known identity nor a selectable slot.
function orderMenu({ breach, visible, hidden, limited, total, accessed, automatic }: ReturnType<typeof accessCandidates>): Decision {
  const { g, site, priorAccess } = breach
  const server = site.id
  const options: Option[] = visible.map((p) => ({
    kind: 'choice',
    cardPick: true,
    pickPurpose: 'access',
    card: p.uid,
    ...(p.zone === 'discard' && p.faceup && { pickByTitle: true }),
    ...(p.zone === 'discard' && p.faceup && p.card.type === 'agenda' && archivesStealHint(g, p)),
    ...accessCardDisplay(g, p),
  }))
  if (hidden.length)
    options.push({
      kind: 'choice',
      pickPurpose: 'access',
      ...labeled(msg(server === 'hq' ? 'Random card from HQ' : 'Next card from R&D')),
      [choiceValue]: 'central/' + server,
    })
  const shortcuts = g.run!.flags.archivesShortcuts
  if (server === 'archives' && shortcuts) {
    if (shortcuts >= 3) {
      const observers = archivesObservers(g)
      if (continuingArchivesPicks(g) || observers.some(c => def(c).declineRest?.quick))
        visible.forEach((p, i) => {
          const offer = archivesOffer(g, p, observers)
          if (offer) options[i].archives = offer
        })
    }
    const discards = visible.filter(p => p.zone === 'discard' && p.faceup)
    const offered = new Set<string>()
    for (const t of g.activeCards('runner')) {
      if (offered.has(t.id)) continue
      const timing = declineTiming(g, t)
      // Earlier saved menus could decline access abilities but not replacements.
      const canUse = timing === 'access' ? def(t).on?.access ? accessTrigger : optionalArchivesAbility
        : timing === 'beforeArchivesAccess' && shortcuts >= 2 ? beforeArchivesAccess : undefined
      if (!canUse) continue
      let eligible = 0
      for (const p of discards) if (canUse(g, t, p) && ++eligible === 2) break
      if (eligible < 2) continue
      offered.add(t.id)
      options.push(declineRestOption(t, 'skip-faceup'))
    }
  }
  return {
    side: 'runner', phase: 'choice', options, priorAccess: priorView(priorAccess),
    ...promptFields(joinMessages([serverName(site.label), total
      ? msg('Choose access {0} of {1}', accessed + 1, total) : msg('Choose access {0}', accessed + 1)])),
    ...hintFields(limited ? msg('{0} limits you to 1 other card.', cardName(limited)) : automaticHint(automatic.length)),
  }
}

const onOrder = reply(function* (order: AccessOrder, { decision, index }: { decision: Decision; index: number }): Flow {
  const { breach } = order, { g } = breach
  const candidates = offeredAccess(order)
  const { accessSource: tool, card } = decision.options[index]
  // Scope to this breach, even if a replacement left the access count
  // unchanged. Old recordings skip the final order and replay their keys.
  if (tool) delete g.run!.flags.archivesPicks
  else if (g.cardPoolVersion >= 10 && decision.options.some(o => o.archives))
    g.run!.flags.archivesPicks = g.flags['breach:archives']
  delete g.run!.flags.archivesShortcuts
  if (!tool) {
    // The central pile is one anonymous choice. Root and Archives
    // choices identify public board slots independently of menu order.
    const slot = card ? candidates.visible.findIndex(p => p.uid === card) : candidates.visible.length
    if (slot < 0 || (!card && !candidates.hidden.length)) throw Error('Missing access target')
    return yield* takeAccess(candidates, slot)
  }
  declineFaceupDiscards(g, tool, candidates.visible, decision)
  return yield* nextAccess(breach)
})
const chooseOrder = domainQuestion({ choose: 'access-order' }, (order: AccessOrder) => orderMenu(offeredAccess(order)), onOrder, true)

// Only the Corp receives the HQ picker. Hidden candidates are recalculated
// from the breach cursor on restore, including prior accesses and exclusions.
const chooseHQ = ask({choose:'select-hq-access'},
  ({breach}:BreachStep) => breach.g.pick('corp',msg('Corp chooses the HQ cards'),accessCandidates(breach).hidden),
  function* ({ breach, index, total, automaticCount, countOther }, p): Flow {
    if (!p) return
    breach.remaining--
    breach.visited.add(p.uid + ':' + p.zone)
    // A reopened question has an implicit game reference at its root.
    // Only the breach cursor belongs in the next access transaction.
    return yield* breach.g.access(p, { breach, index, total, automaticCount, countOther })
  })

function* takeAccess({ breach, visible, hidden, limited, accessed, total, automatic }: ReturnType<typeof accessCandidates>, i: number): Flow {
  const { g, visited } = breach
  const p = visible[i] ?? centralAccess(breach, hidden)
  if (!p) return yield* chooseHQ({ breach, index: accessed + 1, total, automaticCount: automatic.length || undefined, countOther: true })
  if (!visible[i]) breach.remaining--
  visited.add(p.uid + ':' + p.zone)
  return yield* g.access(p, {
    breach, index: accessed + 1, total, automaticCount: automatic.length || undefined, countOther: limited?.uid !== p.uid,
  })
}

export function* advanceBreach(step: BreachStep, id: string, result?: AccessResult): Flow {
  const { breach, index } = step
  const observed = (result?.kind === 'trashed' || result?.kind === 'stolen') &&
    breach.g.activeCards().some(p => def(p).on?.cleanBreach)
  advance(step, result?.kind, observed)
  breach.priorAccess = result && { id, index, result }
  return yield* nextAccess(breach)
}

function gripCost(g: Match, p: Piece, key: 'stealGrip' | 'trashGrip') {
  const sources: Piece[] = []
  const grip = g.mod(key, p, undefined, card => sources.push(card))
  return { grip, sources }
}

// A trash effect outside access owes the same fee as a normal trash.
// The caller skips this target if the Runner cannot pay the whole cost.
export function payTrashGrip(g: Match, p: Piece) {
  const { grip, sources } = gripCost(g, p, 'trashGrip')
  if (grip > g.runner.hand.length) return false
  payGrip(g, grip, sources)
  return true
}

function payGrip(g: Match, n: number, sources: Piece[]) {
  if (!n) return
  for (let i = 0; i < n; i++) {
    const t = g.runner.hand[g.random(g.runner.hand.length)]
    g.move(t, 'deck')
    if (t.zone === 'deck') g.runner.deck.push(g.runner.deck.shift()!)
  }
  // The cost and its public sources are known. The sampled cards and
  // the identity of the card being accessed may both still be private.
  g.log(L.runner(L.text(n === 1 ? 'Runner puts {n} random card from grip on the bottom of the stack'
    : 'Runner puts {n} random cards from grip on the bottom of the stack', { n }), ...g.resources.attribution(sources)))
}

const gripMessages = (n: number) => n ? [msg('return {0} random cards', n)] : []
const describeGrip = (n: number) => n ? ' · return ' + n + ' random cards' : ''

// A prior access can remain visible while triggers change the game. Keep
// the original reasons and prices, not the menu or a fresh affordability test.
type Restriction =
  | { reason: 'run' | 'access' | 'copies'; source: string }
  | { reason: 'prohibited' | 'additionalCost' }
  | { reason: 'grip'; sources: string[]; count: number; short: boolean }
  | { reason: 'fee'; sources: string[]; amount: number }
  | { reason: 'credits'; fee: number; available: number }

function restriction(g: Match, p: Piece): Restriction {
  const r = g.run
  if (r?.accessLock) return { reason: 'run', source: r.accessLock }
  const source = g.protectedBy(p)
  if (source) return { reason: r?.protectedAccess?.card === p ? 'access' : 'copies', source }
  return { reason: 'prohibited' }
}

function gripRestriction(g: Match, count: number, sources: Piece[]): Restriction {
  return { reason: 'grip', sources: sources.map(p => p.id), count, short: g.runner.hand.length < count }
}

const printName = (id: string) => cardName(cards[id])
function restrictionHint(id: string, verb: 'steal' | 'trash', rule: Restriction, imposed?: Message) {
  const action = verb === 'steal' ? msg('steal') : msg('trash')
  switch (rule.reason) {
    case 'run': return msg('{0} prevents stealing and trashing this run.', printName(rule.source))
    case 'access': return msg('{0} prevents stealing or trashing this agenda on this access.', printName(rule.source))
    case 'copies': return msg('{0} protects every copy of {1} for the rest of the run.', printName(rule.source), printName(id))
    case 'prohibited': return msg('You can’t {0} this card on this access.', action)
    case 'additionalCost': {
      // An upgrade may add a cost to an agenda with no printed steal
      // label. Older saved summaries have no copy of the imposed price.
      const cost = registry[id].stealLabel
      if (cost) return msg('Can’t steal · you must {0}.', cost)
      return imposed ? additionalCost(imposed) : msg('You can’t {0} this card on this access.', action)
    }
    case 'credits': return msg('Can’t steal · need {0}₡ · {1}₡ available.', rule.fee, rule.available)
    case 'fee': return msg('{0} · +{1}₡ to steal.', joinMessages(rule.sources.map(printName), ', '), rule.amount)
    case 'grip': {
      const source = joinMessages(rule.sources.map(printName), ', ')
      return rule.short
        ? msg('Can’t {0} · {1} requires {2} cards in your grip.', action, source, rule.count)
        : msg('{0} · To {1}, put {2} on the bottom of your stack.', source, action, msg('{0} random cards from your grip', rule.count))
    }
  }
}

function basicAccess(access: 'leave' | 'steal' | 'trash') {
  return { kind: 'choice', access, [choiceValue]: access }
}

// The Archives picker is public-card information, but any costs or
// restrictions here are private to the deciding Runner. Quote only
// simple costs before access. Triggers and waivers can change the offer.
function archivesStealHint(g: Match, p: Piece) {
  const d = g.abilitiesOf(p)
  if (accessAbility(g, p) || g.run?.freeStealTitles?.has(p.id) || observedAccess(g, p, archivesObservers(g))) return
  if (g.protectedBy(p) || g.mod('noSteal', p) || g.run?.flags.noSteal) return { pickVerb: 'Access · can’t steal' }
  const fee = (d.stealFee?.(g, p) ?? 0) + g.mod('stealCost', p)
  if (g.mod('stealNet', p) || g.mod('stealGrip', p) || g.mod('stealClicks', p)) return
  const hint = fee && !d.stealLabel ? msg('Access · {0}₡ to steal', fee)
    : !fee && d.stealLabel ? msg('Access · {0} to steal', d.stealLabel) : undefined
  if (hint) return { pickVerb: english(hint), ...(g.cardPoolVersion >= 10 && { pickVerbMessage: hint }) }
}

// A free steal is mandatory. Offer a decline only when there is an
// additional cost. Card abilities can still replace the normal access.
function stealOptions(g: Match, p: Piece, restrictions: Restriction[], unavailable?: UnavailableAction[]): Option[] {
  const leave: Option = { ...basicAccess('leave'), ...labeled(msg('Leave card')) }
  if (p.card.type !== 'agenda') return [leave]
  if (g.protectedBy(p) || g.mod('noSteal', p) || g.run?.flags.noSteal) {
    restrictions.push(restriction(g, p))
    return [leave]
  }
  const d = g.abilitiesOf(p)
  const { grip, sources } = gripCost(g, p, 'stealGrip')
  const printed = d.stealFee?.(g, p) ?? 0
  const fees = printed ? [p] : []
  const surcharge = g.mod('stealCost', p, undefined, card => fees.push(card))
  if (grip) restrictions.push(gripRestriction(g, grip, sources))
  const extraFees = fees.filter(t => t !== p)
  if (extraFees.length) restrictions.push({ reason: 'fee', sources: extraFees.map(t => t.id), amount: surcharge })
  const available = g.money('runner')
  const clickSources: Piece[] = []
  const clicks = g.mod('stealClicks', p, undefined, q => clickSources.push(q))
  const net = g.mod('stealNet', p), damageCost = d.stealDamageCost ?? 0
  const { fee, shortCredits, blocked, additional, canSteal, optional } = stealTerms({
    printed, surcharge, available, grip, hand: g.runner.hand.length, clicks: g.runner.clicks,
    extraClicks: clicks, printedClicks: d.ai?.stealCost?.clicks ?? 0, net, damageCost,
    prevents: net + damageCost > 0 && preventsDamageCost(g, 'net'), permitted: d.canSteal?.(g, p) !== false,
    before: !!d.beforeSteal, label: !!d.stealLabel,
  })
  if (shortCredits) restrictions.push({ reason: 'credits', fee, available })
  if (blocked) restrictions.push(additional ? { reason: 'additionalCost' } : restriction(g, p))
  const costs = [...(net ? [msg('{0} net damage', net)] : []), ...(clicks ? [L.clicks(clicks)] : []), ...(fee ? [msg('{0}₡', fee)] : []), ...(d.stealLabel ? [d.stealLabel] : []), ...gripMessages(grip)]
  if (!canSteal) {
    const missing = restrictions.filter(r => r.reason === 'credits' || r.reason === 'additionalCost' || (r.reason === 'grip' && r.short))
    if (missing.length && unavailable) {
      const cost = joinMessages(costs)
      unavailable.push({
        access: 'steal', terms: { effect: msg('Steal'), cost },
        reason: joinMessages(missing.map(r => restrictionHint(p.id, 'steal', r, cost)), ' '),
      })
    }
    return [leave]
  }
  const steal: Option = {
    ...basicAccess('steal'),
    creditCost: fee,
    poolAfter: poolAfter(g, 'runner', fee, available),
    ...labeled(joinMessages([msg('Steal {0}', cardName(p)), ...costs])),
    exec: function* () {
      if (clicks) g.spendClicks('runner', clicks, clickSources)
      payGrip(g, grip, sources)
      return yield* g.payFee(fee, fees, 'steal')
    },
  }
  return optional ? [steal, leave] : [steal]
}

function offerAccessAbilities(g: Match, p: Piece, options: Option[], notes: Message[], step?: BreachStep, unavailable?: UnavailableAction[]) {
  const r = g.run
  const { grip, sources } = gripCost(g, p, 'trashGrip')
  const prohibited = !!g.mod('cannotTrash', p)
  const discard = p.zone === 'discard'
  const priceable = !discard && !prohibited && p.card.trash != null
  const fees: Piece[] = []
  const modifier = priceable ? g.mod('trashCost', p, undefined, card => fees.push(card)) : 0
  const credits = priceable ? g.money('runner', 'trash', p) : 0
  const { canTrash, cost, bonus, available, affordable } = trashTerms(discard, prohibited, grip, g.runner.hand.length,
    p.card.trash ?? 0, modifier, credits, r?.flags.trashCredits || 0)
  if (p.zone !== 'discard' && p.card.trash != null) {
    if (prohibited) notes.push(restrictionHint(p.id, 'trash', restriction(g, p)))
    else if (grip) notes.push(restrictionHint(p.id, 'trash', gripRestriction(g, grip, sources)))
  }
  if (priceable && (canTrash || unavailable)) {
    const change = cost - p.card.trash!
    if (change && canTrash) {
      const discounts = fees.map(t => cardName(t))
      if (g.heistEffects?.trashDiscount) discounts.push(msg(g.heistEffects.trashDiscount))
      notes.push(msg('{0} · {1}₡ to trash.', joinMessages(discounts, ', '), change > 0 ? opaque('+' + change) : change))
    }
    const costs = [msg('{0}₡', cost), ...gripMessages(grip)]
    if (!affordable) {
      const missing = canTrash ? [] : [restrictionHint(p.id, 'trash', gripRestriction(g, grip, sources))]
      if (available < cost) {
        const reason = msg('Trash costs {0}₡ · {1}₡ available.', cost, available)
        if (canTrash) notes.push(reason)
        missing.push(reason)
      }
      unavailable?.push({ access: 'trash', terms: { effect: msg('Trash'), cost: joinMessages(costs) }, reason: joinMessages(missing, ' ') })
    } else options.push({
      ...basicAccess('trash'),
      creditCost: cost - bonus,
      poolAfter: bonus ? undefined : poolAfter(g, 'runner', cost, available),
      ...labeled(joinMessages([msg('Trash'), ...costs])),
      exec: function* () {
        payGrip(g, grip, sources)
        if (bonus && r) r.flags.trashCredits -= bonus
        return yield* g.fund('runner', cost - bonus, { purpose: 'trash', target: p })
      },
    })
  }
  for (const tool of g.activeCards('runner')) {
    const d = def(tool)
    const blocked = prohibited && p.zone !== 'discard' && d.payUnderTrashProhibition
    if (programLocked(g, tool, true) || !d.accessAbilities || (!canTrash && !d.nonTrashAccess && !blocked)) continue
    if (step?.breach.site.id === 'archives' && declinedInArchives(g, tool, p)) continue
    const cost = d.nonTrashAccess || blocked ? 0 : grip
    for (const option of d.accessAbilities(g, tool, p)) {
      const use = option.exec
      if (!use) continue
      options.push({
        ...option,
        access: d.nonTrashAccess || blocked ? 'ability' : 'trash',
        accessSource: tool.id,
        accessUid: tool.uid,
        [sourcePiece]: tool,
        [choiceValue]: JSON.stringify(['use', tool.uid, option[choiceValue]]),
        ...labeled(joinMessages([option.labelMessage, ...gripMessages(cost)])),
        pickVerb: option.pickVerb && option.pickVerb + describeGrip(cost),
        pickVerbMessage: option.pickVerb ? joinMessages([option.pickVerbMessage ?? msg(catalogKey(option.pickVerb)), ...gripMessages(cost)]) : undefined,
        exec: () => {
          payGrip(g, cost, sources)
          if (tool.card.type === 'hardware') g.payments.note('usedHardware')
          return use()
        },
      })
    }
  }
}

function accessChoices(g: Match, p: Piece, step?: BreachStep, unavailable?: UnavailableAction[]) {
  const restrictions: Restriction[] = []
  const options = stealOptions(g, p, restrictions, unavailable)
  const imposed = unavailable?.find(entry => entry.access === 'steal')?.terms.cost
  const notes = restrictions.map(rule => restrictionHint(p.id, 'steal', rule, imposed))
  offerAccessAbilities(g, p, options, notes, step, unavailable)
  const actions = options.map((o): AccessKind => {
    if (o.access !== 'trash') return 'other'
    const tool = o[sourcePiece]
    if (tool && def(tool).requiresFreeAccessTrash?.(g, tool, p)) return 'required'
    return o.accessSource ? 'tool' : 'basic'
  })
  const force = !!g.flags['forceTrash:' + p.uid]
  const installed = p.zone === 'installed' && !!g.abilitiesOf(p).mandatoryAccessTrash
  return { options: mandatory(options, actions, force, installed), notes, restrictions }
}

export type AccessResult =
  | { kind: 'left'; zone: Piece['zone']; root?: Site }
  | { kind: 'blocked'; restrictions: Restriction[] }
  | { kind: 'stolen' | 'accessed'; paid?: number }
  | { kind: 'hosted'; host: string; paid?: number }
  | { kind: 'trashed'; tool?: string; paid?: number }

type PriorAccess = { id: string; index: number; result: AccessResult }

function accessSummary(id: string, result: AccessResult): Message {
  switch (result.kind) {
    case 'blocked': return joinMessages(result.restrictions.map(rule => restrictionHint(id, 'steal', rule)), ' ')
    case 'left': return result.root ? msg('Left in {0} root', serverName(result.root.label))
      : result.zone === 'hand' ? msg('Left in HQ') : result.zone === 'deck' ? msg('Left in R&D')
      : result.zone === 'discard' ? msg('Left in Archives') : msg('Left in place')
    case 'stolen': return receipt(msg('Stolen'), result.paid)
    case 'accessed': return receipt(msg('Accessed'), result.paid)
    case 'hosted': return receipt(msg('Hosted on {0}', printName(result.host)), result.paid)
    case 'trashed': return receipt(result.tool ? msg('Trashed with {0}', printName(result.tool)) : msg('Trashed to Archives'), result.paid)
  }
}

function priorView(prior?: PriorAccess): View['priorAccess'] {
  if (!prior) return
  const { id, index, result } = prior
  const summaryMessage = accessSummary(id, result)
  return { id, index, summary: english(summaryMessage), summaryMessage }
}

function automaticAccess(g: Match, p: Piece, step?: BreachStep): AccessResult | undefined {
  if (p.zone !== 'discard' || !p.faceup || g.manualTiming('runner')) return
  const { options, notes, restrictions } = accessChoices(g, p, step)
  if (options.length !== 1 || options[0].exec) return
  if (p.card.type === 'agenda') g.report(
    { kind: 'run', side: 'runner', blockedSteal: p.id },
    L.source(p, L.join(notes, ' ')),
    'runner',
  )
  return restrictions.length ? { kind: 'blocked', restrictions } : { kind: 'left', zone: p.zone }
}

function accessMenu(g: Match, p: Piece, step?: BreachStep): Decision {
  const blockedAccess: UnavailableAction[] = []
  const { options, notes } = accessChoices(g, p, step, blockedAccess)
  const hint = automaticHint(step?.automaticCount)
  const hints = hint ? [...notes, hint] : notes
  return {
    phase: 'access', side: 'runner', ...promptFields(msg('Access · {0}', cardName(p))), focus: p, options, priorAccess: priorView(step?.breach.priorAccess),
    ...(blockedAccess.length && { blockedAccess }),
    ...hintFields(hints.length ? joinMessages(hints, ' ') : undefined),
  }
}

// Payment and trash reactions can suspend again. Keep just the selected
// instruction and its quote, never the list of alternative abilities.
function selectedAccess({ decision, index }: { decision: Decision; index: number }) {
  const chosen = decision.options[index]
  return {
    exec: chosen.exec, creditCost: chosen.creditCost, tool: chosen[sourcePiece],
    steal: chosen[choiceValue] === 'steal', canSteal: decision.options.some(o => o.access === 'steal'),
  }
}

// The same access owns its decision, any quoted cost and its outcome.
// Automatic Archives accesses belong to the batch, without a reveal scope.
type Accessing = Access & { batch?: ArchivesBatch }
function complete(data: Accessing, result: AccessResult) {
  return data.batch ? remainingArchives(data.batch) : data.g.finishAccess(data, result)
}

export function* accessDecision(data: Access): Flow {
  const automatic = automaticAccess(data.g, data.p, data.step)
  if (automatic) return yield* complete(data, automatic)
  return yield* chooseAccess(data)
}

const onAccess = reply(function* (data: Accessing, answer: { decision: Decision; index: number }): Flow {
  const { g, p } = data
  const chosen = selectedAccess(answer)
  if (!chosen.exec) {
    if (p.card.type === 'agenda') {
      if (!chosen.canSteal) {
        const { notes, restrictions } = accessChoices(g, p, data.step)
        g.logSelection('runner', L.source(p, joinMessages(notes, ' ')))
        return yield* complete(data, { kind: 'blocked', restrictions })
      }
      g.logSelection('runner', L.runner(L.text('Runner declines to pay to steal {card}', { card: L.card(p) })))
    }
    return yield* complete(data, { kind: 'left', zone: p.zone, root: g.servers.find(s => s.root.includes(p)) })
  }
  // Keep the originating effect's attribution when paying an imposed fee.
  // Other access abilities and the ordinary trash are Runner instructions.
  const { tool, creditCost } = chosen
  if (chosen.steal)
    return yield* access.resolve({ ...data, creditCost, method: 'steal', paid: false }, chosen.exec())
  const from = p.zone
  if (tool)
    return yield* access.resolve({ ...data, creditCost, from, method: 'tool', tool }, g.controlled('runner', chosen.exec, tool))
  const source = g.resources.card(p)
  return yield* access.resolve({ ...data, creditCost, from, method: 'trash', paid: false, trashSource: source },
    abilityFlow({ g, side: 'runner', source }, chosen.exec))
})

const chooseAccess = domainQuestion({ choose: 'access-card' }, ({ g, p, step }: Accessing) => accessMenu(g, p, step), onAccess, true)

function receipt(result: Message, creditCost?: number | null) {
  return creditCost ? joinMessages([result, msg('paid {0}₡', creditCost)]) : result
}

// The Runner's access owns the selected method, quote, and starting zone.
// An installed source can be moved or hidden by a payment reaction. Keep
// its original audience for both the payment and the trash itself.
type AccessProgress = Accessing & { creditCost?: number | null } & (
  | { method: 'steal'; paid: boolean; netPaid?: true }
  | { method: 'trash'; from: Piece['zone']; paid: boolean; trashSource: ReturnType<Match['resources']['card']> }
  | { method: 'tool'; from: Piece['zone']; tool: Piece }
  | { event: 'accessTrash'; tool?: Piece }
)

const access = mechanic('access', function* (data: AccessProgress): Flow {
  const { g, p, creditCost } = data
  const paid = creditCost || undefined
  const method = 'event' in data ? 'done' : data.method
  const net = 'method' in data && data.method === 'steal' && !data.paid && !data.netPaid ? g.mod('stealNet', p) : 0
  const { next, publish } = outcome(method, 'paid' in data && data.paid, 'netPaid' in data && !!data.netPaid,
    net, !!p.faceup, 'from' in data && data.from === 'discard', p.zone === 'discard', p.host?.owner === 'runner')
  if ('event' in data) return yield* complete(data, { kind: 'trashed', tool: data.tool?.id, paid })
  if (data.method === 'steal') {
    if (next === 'damage') return yield* access.resolve({ ...data, netPaid: true }, g.damage(net, 'net', p, true))
    if (next === 'agenda') return yield* access.resolve({ ...data, paid: true },
      g.agenda(p, 'runner', false, data.step?.breach.origin ?? data.batch?.origin))
    return yield* complete(data, { kind: 'stolen', paid })
  }
  if (next === 'trash' && data.method === 'trash') {
    const trash = abilityFlow({ g, side: 'runner', source: data.trashSource }, () => g.trash(p, true))
    return yield* access.resolve({ ...data, paid: true }, trash)
  }
  if (publish) g.resources.publish(p, 'access')
  if (next === 'emit') {
    g.flags.accessTrash = (g.flags.accessTrash || 0) + 1
    const { previous, source, protectedRun, step, batch } = data
    return yield* access.resolve({
      g, p, previous, source, protectedRun, step, batch, event: 'accessTrash', creditCost,
      tool: data.method === 'tool' ? data.tool : undefined,
    }, g.emit('accessTrash', p))
  }
  if (next === 'hosted')
    return yield* complete(data, { kind: 'hosted', host: p.host!.id, paid })
  return yield* complete(data, { kind: 'accessed', paid })
}, (child, state) =>
  'event' in state ? child.event === state.event :
  state.method === 'tool' ? child.source === state.tool && child.ability :
  state.method === 'steal' && state.netPaid && !state.paid ? child.damage :
  !state.paid ? state.method === 'trash' ? child.pays('runner', state.p, state.creditCost ?? undefined, 'trash') :
    child.funding ? child.funding.purpose === 'steal' && child.funding.amount === state.creditCost :
    child.controller === 'corp' ? child.event === 'payment' : child.mechanic === 'steal-fee' :
  state.method === 'steal' ? child.agenda : child.trash)
