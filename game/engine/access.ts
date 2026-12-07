import { after, follow, question, request } from './effects.ts'
import { cardName, joinMessages, labeled, msg, serverName, type Message } from './messages.ts'
import * as L from './logMessages.ts'
import { promptFields, hintFields, choiceValue, sourcePiece, type Decision, type Flow, type Run, type Site, type Piece, type Option } from './api.ts'
import type { Match } from './match.ts'
import type { View } from '../types.ts'
import { poolAfter } from './payments.ts'
import { def, modifierSources, title } from './pieces.ts'
import { isVisible } from './projection.ts'

export type BreachStep = {
  server: string
  index: number
  total?: number
  priorAccess?: View['priorAccess']
  automaticHint?: Message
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

function observedAccess(g: Match, p: Piece, observers: Piece[]) {
  return observers.some(t => {
    const d = def(t)
    return (d.on?.beforeArchivesAccess && d.when?.beforeArchivesAccess?.(g, t, p) !== false) ||
      (d.on?.access && d.when?.access?.(g, t, p) !== false) ||
      (d.nonTrashAccess && d.accessAbilities?.(g, t, p).some(o => o.exec))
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

// A dormant effect still needs its normal access. It is safe to choose a
// first card only when none of the remaining choices can enable another.
function dormantAccess(g: Match, p: Piece) {
  if (p.zone !== 'discard' || !p.faceup || p.card.type === 'agenda') return false
  const hint = accessAbility(g, p)?.order
  return (typeof hint === 'function' ? hint(g, p, p) : hint) === 'dormant'
}

export function* breachCards(g: Match, server: string): Flow {
  const r = g.run!,
    site = g.servers.find((s) => s.id === server)
  if (!site) return
  r.phase = 'breach'
  r.flags['breach:' + server] = 1
  g.flags['breach:' + server] = (g.flags['breach:' + server] || 0) + 1
  g.heistEffects?.breach(g, server)
  const mainBonus = server === 'hq' || server === 'rd' ? g.flags.nextMainAccess ?? 0 : 0
  if (mainBonus) {
    r.extra += mainBonus
    delete g.flags.nextMainAccess
  }
  return yield* follow(g.emit('breach'), afterBreach, { g, r, site, server })
}

type Breaching = { g: Match; r: Run; site: Site; server: string }
type Breach = Breaching & {
  n: number; start: number; legacyOrder: boolean; visited: Set<string>; priorAccess?: View['priorAccess']
}

const afterBreach = after('breach', 'start', function* (data: Breaching): Flow {
  return yield* follow(data.g.emit('accessCount'), afterCount, data)
})

const afterCount = after('breach', 'count', function* (data: Breaching): Flow {
  const { g, r, server } = data
  const n = 1 + r.extra + g.mod('access', undefined, 'runner')
  const start = r.accessed
  // A migrated input can reopen the original Archives ordering for this
  // breach only, including when a player rewinds to the suspended question.
  const legacyOrder = server === 'archives' && g.replayRule === 'archives-order'
  const breach: Breach = { ...data, n, start, legacyOrder, visited: new Set() }
  if (server === 'archives') {
    g.flags.archivesFlipped = g.corp.discard.filter((c) => !c.faceup).length
    for (const p of g.corp.discard) p.faceup = true
    if (g.flags.archivesFlipped) {
      g.disclose()
      return yield* follow(g.emit('archivesFlipped'), afterFlip, breach)
    }
  }
  return yield* nextAccess(breach)
})

const afterFlip = after('breach', 'archivesFlipped', nextAccess)
function* nextAccess(breach: Breach): Flow {
  const { g, r, site, server, n, start, legacyOrder, visited } = breach
  if (r.ended) return
  const limited = modifierSources(g, 'oneOtherAccess', 'corp').find(t => def(t).mod?.oneOtherAccess?.(g, t))
  const newCard = (p: Piece) =>
    !visited.has(p.uid + ':' + p.zone) &&
    !r.flags['skip:' + p.uid] &&
    r.flags['excluded:' + p.uid] !== g.flags['breach:' + server] &&
    (!r.flags.onlyAccess || !!r.flags['only:' + p.uid]) &&
    (!limited || !r.flags.othersAccessed || limited.uid === p.uid)
  const visible = site.root.filter(newCard)
  const automatic: Piece[] = []
  let independent = false
  if (server === 'archives') {
    const smart = !legacyOrder && !limited && !r.flags.accessLimit && !g.manualTiming('runner')
    const observers = smart ? archivesObservers(g) : []
    for (const p of g.corp.discard) {
      if (!newCard(p)) continue
      if (smart && !needsAccessOrder(g, p, observers)) automatic.push(p)
      else visible.push(p)
    }
    independent = smart && !observers.length && visible.length > 1 && visible.every(p => dormantAccess(g, p))
  }
  if (legacyOrder && visible.length && !limited && !r.flags.accessLimit && !g.manualWindows.runner &&
      visible.every(p => p.faceup && p.zone === 'discard' && p.card.type !== 'agenda' && !def(p).access) &&
      !archivesObservers(g).length) {
    automatic.push(...visible)
    visible.length = 0
  }
  const hidden =
    n <= 0
      ? []
      : server === 'hq'
      ? g.corp.hand.filter(newCard)
      : server === 'rd'
      ? g.corp.deck.filter(newCard)
      : []
  // Keep the uninteresting cards available until all other accesses
  // finish. An earlier choice can enable a tool or change a steal cost.
  if (!hidden.length && !visible.length) return yield* remainingArchives({ g, server, automatic, index: 0 })
  // Recompute each time. A triggered effect can change the available
  // cards, and restrictions can make a final count unpredictable.
  const before = r.accessed
  const accessed = before - start
  // Progress ticks count the individual accesses. The automatic batch is
  // described separately, including when there's no order picker.
  const total = limited || r.flags.accessLimit ? undefined
    : accessed + visible.length + Math.min(hidden.length, Math.max(n, 0))
  // Only the count is public. A private R&D access (or an order
  // choice before it) must never project a card to the other seat.
  if (r.replacement?.target === server && r.replacement.total !== total)
    r.replacement = Object.freeze({ ...r.replacement, total })
  const automaticHint = automatic.length === 0 ? undefined
    : automatic.length === 1 ? msg('{0} other card resolves automatically.', 1)
    : msg('{0} other cards resolve automatically.', automatic.length)
  const order = { breach, visible, hidden, limited, before, accessed, total, automaticHint }
  if (visible.length + Number(!!hidden.length) > 1) {
    // Older recordings that stopped for an order reopen that exact question.
    const selected = independent ? g.effectOrder('runner', () => 0, () => orderMenu(order)) : undefined
    if (selected === undefined) return yield* follow(request(chooseOrder, order), onOrder, order)
    return yield* takeAccess(order, selected)
  }
  return yield* takeAccess(order, 0)
}

type ArchivesBatch = { g: Match; server: string; automatic: Piece[]; index: number }
const afterAutomatic = after('breach', 'automaticAgenda', remainingArchives)
function* remainingArchives(batch: ArchivesBatch): Flow {
  const { g, server, automatic } = batch
  while (batch.index < automatic.length) {
    const p = automatic[batch.index++]
    g.noteAccess(p, server)
    if (p.card.type === 'agenda') return yield* follow(accessDecision(g, p), afterAutomatic, batch)
  }
  if (automatic.length) g.report(
    { kind: 'run', side: 'runner' },
    L.run(L.text(automatic.length === 1 ? 'Access {n} remaining card in {server}' : 'Access {n} remaining cards in {server}',
      { n: automatic.length, server: L.msg('Archives') })),
  )
}

type AccessOrder = {
  breach: Breach; visible: Piece[]; hidden: Piece[]; limited?: Piece; before: number
  accessed: number; total?: number; automaticHint?: Message
}

// Root cards have public board slots even while unrezzed. Central
// contents have neither a known identity nor a selectable slot.
const chooseOrder = question('breach', 'chooseAccess', orderMenu)
function orderMenu({ breach, visible, hidden, limited, total, accessed, automaticHint }: AccessOrder): Decision {
  const { g, server, site, priorAccess } = breach
  const options: Option[] = visible.map((p) => ({
    kind: 'choice',
    cardPick: true,
    pickPurpose: 'access',
    card: p.uid,
    ...(p.zone === 'discard' && p.faceup && { pickByTitle: true }),
    ...(p.zone === 'discard' && p.faceup && p.card.type === 'agenda' && {
      pickVerb: archivesStealHint(g, p),
    }),
    ...(isVisible('runner', p) ? { ...labeled(cardName(title(p))), id: p.id } : { ...labeled(g.hiddenMessage(p)) }),
  }))
  if (hidden.length)
    options.push({
      kind: 'choice',
      pickPurpose: 'access',
      ...labeled(msg(server === 'hq' ? 'Random card from HQ' : 'Next card from R&D')),
      [choiceValue]: 'central/' + server,
    })
  return {
    side: 'runner', phase: 'choice', options, priorAccess,
    ...promptFields(joinMessages([serverName(site.label), total
      ? msg('Choose access {0} of {1}', accessed + 1, total) : msg('Choose access {0}', accessed + 1)])),
    ...hintFields(limited ? msg('{0} limits you to 1 other card.', cardName(title(limited))) : automaticHint),
  }
}

const onOrder = after('breach', 'accessOrder', takeAccess)
function* takeAccess({ breach, visible, hidden, limited, before, accessed, total, automaticHint }: AccessOrder, i: number): Flow {
  const { g, server, visited, priorAccess } = breach
  let p = visible[i]
  if (!p) {
    p = hidden[server === 'hq' ? g.random(hidden.length) : 0]
    breach.n--
  }
  visited.add(p.uid + ':' + p.zone)
  const access = g.accessNext(p, { server, index: accessed + 1, total, priorAccess, automaticHint })
  return yield* follow(access, afterAccess, { breach, before, countOther: limited?.uid !== p.uid })
}

type Accessed = { breach: Breach; before: number; countOther: boolean }
const afterAccess = after('breach', 'access', function* ({ breach, before, countOther }: Accessed, prior: View['priorAccess']): Flow {
  breach.priorAccess = prior
  if (breach.r.accessed > before && countOther) breach.r.flags.othersAccessed = 1
  return yield* nextAccess(breach)
})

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
    g.runner.deck.push(g.runner.deck.shift()!)
  }
  // The cost and its public sources are known. The sampled cards and
  // the identity of the card being accessed may both still be private.
  g.log(L.runner(L.text(n === 1 ? 'Runner puts {n} random card from grip on the bottom of the stack'
    : 'Runner puts {n} random cards from grip on the bottom of the stack', { n }), ...g.resources.attribution(sources)))
}

const gripMessages = (n: number) => n ? [msg('return {0} random cards', n)] : []
const describeGrip = (n: number) => n ? ' · return ' + n + ' random cards' : ''

function lockHint(g: Match, p: Piece, verb: 'steal' | 'trash') {
  const r = g.run
  if (r?.accessLock) return msg('{0} prevents stealing and trashing this run.', cardName(r.accessLock))
  const source = g.protectedBy(p)
  if (source) return r?.protectedAccess?.card === p
    ? msg('{0} prevents stealing or trashing this agenda on this access.', cardName(source))
    : msg('{0} protects every copy of {1} for the rest of the run.', cardName(source), cardName(title(p)))
  return msg('You can’t {0} this card on this access.', verb === 'steal' ? msg('steal') : msg('trash'))
}

function gripHint(g: Match, verb: 'steal' | 'trash', grip: number, sources: Piece[]) {
  const source = joinMessages(sources.map(t => cardName(title(t))), ', ')
  return g.runner.hand.length < grip
    ? msg('Can’t {0} · {1} requires {2} cards in your grip.', verb === 'steal' ? msg('steal') : msg('trash'), source, grip)
    : msg('{0} · To {1}, put {2} on the bottom of your stack.', source, verb === 'steal' ? msg('steal') : msg('trash'), msg('{0} random cards from your grip', grip))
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
  if (g.protectedBy(p) || g.run?.flags.noSteal) return 'Access · can’t steal'
  const fee = (d.stealFee?.(g, p) ?? 0) + g.mod('stealCost', p)
  if (g.mod('stealGrip', p)) return
  if (fee && !d.stealLabel) return 'Access · ' + fee + '₡ to steal'
  if (!fee && d.stealLabel) return 'Access · ' + d.stealLabel + ' to steal'
}

// A free steal is mandatory. Offer a decline only when there is an
// additional cost. Card abilities can still replace the normal access.
function stealOptions(g: Match, p: Piece, notes: Message[]): Option[] {
  const leave: Option = { ...basicAccess('leave'), ...labeled(msg('Leave card')) }
  if (p.card.type !== 'agenda') return [leave]
  if (g.protectedBy(p) || g.run?.flags.noSteal) {
    notes.push(lockHint(g, p, 'steal'))
    return [leave]
  }
  const d = g.abilitiesOf(p)
  const { grip, sources } = gripCost(g, p, 'stealGrip')
  const printed = d.stealFee?.(g, p) ?? 0
  const fees = printed ? [p] : []
  const fee = printed + g.mod('stealCost', p, undefined, card => fees.push(card))
  if (grip) notes.push(gripHint(g, 'steal', grip, sources))
  const extraFees = fees.filter(t => t !== p)
  if (extraFees.length) notes.push(msg('{0} · +{1}₡ to steal.', joinMessages(extraFees.map(t => cardName(title(t))), ', '), fee - printed))
  const available = g.money('runner')
  const blocked = d.canSteal?.(g, p) === false
  if (available < fee) notes.push(msg('Can’t steal · need {0}₡ · {1}₡ available.', fee, available))
  if (blocked) notes.push(d.stealLabel ? msg('Can’t steal · you must {0}.', msg(d.stealLabel)) : lockHint(g, p, 'steal'))
  if (grip > g.runner.hand.length || available < fee || blocked) return [leave]
  const steal: Option = {
    ...basicAccess('steal'),
    creditCost: fee,
    poolAfter: poolAfter(g, 'runner', fee, available),
    ...labeled(joinMessages([msg('Steal {0}', cardName(title(p))), ...(fee ? [msg('{0}₡', fee)] : []), ...(d.stealLabel ? [msg(d.stealLabel)] : []), ...gripMessages(grip)])),
    exec: function* () {
      payGrip(g, grip, sources)
      return yield* follow(g.payFee(fee, fees, 'steal'), paidSteal, { g, p })
    },
  }
  return fee || grip || d.beforeSteal ? [steal, leave] : [steal]
}

function offerAccessAbilities(g: Match, p: Piece, options: Option[], notes: Message[]) {
  const r = g.run
  const { grip, sources } = gripCost(g, p, 'trashGrip')
  const prohibited = !!g.mod('cannotTrash', p)
  const canTrash = p.zone !== 'discard' && grip <= g.runner.hand.length && !prohibited
  if (p.zone !== 'discard' && p.card.trash != null) {
    if (prohibited) notes.push(lockHint(g, p, 'trash'))
    else if (grip) notes.push(gripHint(g, 'trash', grip, sources))
  }
  if (canTrash && p.card.trash != null) {
    const fees: Piece[] = []
    const cost = Math.max(0, p.card.trash + g.mod('trashCost', p, undefined, card => fees.push(card)))
    const change = cost - p.card.trash
    if (change) {
      const discounts = fees.map(t => cardName(title(t)))
      if (g.heistEffects?.trashDiscount) discounts.push(msg(g.heistEffects.trashDiscount))
      notes.push(msg('{0} · {1}₡ to trash.', joinMessages(discounts, ', '), change > 0 ? '+' + change : change))
    }
    const bonus = Math.min(cost, r?.flags.trashCredits || 0)
    const available = g.money('runner', 'trash', p) + bonus
    if (available < cost) notes.push(msg('Trash costs {0}₡ · {1}₡ available.', cost, available))
    else options.push({
      ...basicAccess('trash'),
      creditCost: cost - bonus,
      poolAfter: bonus ? undefined : poolAfter(g, 'runner', cost, available),
      ...labeled(joinMessages([msg('Trash'), msg('{0}₡', cost), ...gripMessages(grip)])),
      exec: function* () {
        payGrip(g, grip, sources)
        if (bonus && r) r.flags.trashCredits -= bonus
        return yield* follow(g.fund('runner', cost - bonus, { purpose: 'trash', target: p }), paidTrash, { g, p })
      },
    })
  }
  for (const tool of g.activeCards('runner')) {
    const d = def(tool)
    if (!d.accessAbilities || (!canTrash && !d.nonTrashAccess)) continue
    const cost = d.nonTrashAccess ? 0 : grip
    for (const option of d.accessAbilities(g, tool, p)) {
      const use = option.exec
      if (!use) continue
      options.push({
        ...option,
        access: d.nonTrashAccess ? 'ability' : 'trash',
        accessSource: tool.id,
        accessUid: tool.uid,
        [sourcePiece]: tool,
        [choiceValue]: JSON.stringify(['use', tool.uid, option[choiceValue]]),
        ...labeled(joinMessages([option.labelMessage, ...gripMessages(cost)])),
        pickVerb: option.pickVerb && option.pickVerb + describeGrip(cost),
        pickVerbMessage: option.pickVerb ? joinMessages([option.pickVerbMessage ?? msg(option.pickVerb), ...gripMessages(cost)]) : undefined,
        exec: () => {
          payGrip(g, cost, sources)
          if (tool.card.type === 'hardware') g.payments.note('usedHardware')
          return use()
        },
      })
    }
  }
}

function accessChoices(g: Match, p: Piece) {
  const notes: Message[] = []
  const options = stealOptions(g, p, notes)
  offerAccessAbilities(g, p, options, notes)
  return { options, notes }
}

function automaticAccess(g: Match, p: Piece) {
  if (p.zone !== 'discard' || !p.faceup || g.manualTiming('runner')) return
  const { options, notes } = accessChoices(g, p)
  if (options.length !== 1 || options[0].exec) return
  if (p.card.type === 'agenda') g.report(
    { kind: 'run', side: 'runner', blockedSteal: p.id },
    L.source(title(p), L.join(notes, ' ')),
    'runner',
  )
  return notes.length ? joinMessages(notes, ' ') : msg('Left in Archives')
}

function accessMenu(g: Match, p: Piece, step?: BreachStep): Decision {
  const { options, notes } = accessChoices(g, p)
  const hints = step?.automaticHint ? [...notes, step.automaticHint] : notes
  return {
    phase: 'access', side: 'runner', ...promptFields(msg('Access · {0}', cardName(title(p)))), focus: p, options, priorAccess: step?.priorAccess,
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

export function* accessDecision(g: Match, p: Piece, step?: BreachStep): Flow<Message> {
  const automatic = automaticAccess(g, p)
  if (automatic) return automatic
  return yield* follow(request(chooseAccess, { g, p, step }), onAccess, { g, p })
}

type Access = { g: Match; p: Piece }
const chooseAccess = question('access', 'choose', ({ g, p, step }: Access & { step?: BreachStep }) => accessMenu(g, p, step), true)
const onAccess = after('access', 'choice', function* ({ g, p }: Access, answer: { decision: Decision; index: number }): Flow<Message> {
  const chosen = selectedAccess(answer)
  if (!chosen.exec) {
    if (p.card.type === 'agenda') {
      if (!chosen.canSteal) {
        const reason = joinMessages(accessChoices(g, p).notes, ' ')
        g.logSelection('runner', L.source(title(p), reason))
        return reason
      }
      g.logSelection('runner', L.runner(L.text('Runner declines to pay to steal {card}', { card: L.card(title(p)) })))
    }
    const site = g.servers.find(s => s.root.includes(p))
    return site ? msg('Left in {0} root', serverName(site.label))
      : p.zone === 'hand' ? msg('Left in HQ') : p.zone === 'deck' ? msg('Left in R&D')
      : p.zone === 'discard' ? msg('Left in Archives') : msg('Left in place')
  }
  // Keep the originating effect's attribution when paying an imposed fee.
  // Other access abilities and the ordinary trash are Runner instructions.
  const { tool, creditCost } = chosen
  if (chosen.steal) return yield* follow(chosen.exec(), afterSteal, { creditCost })
  return yield* follow(g.controlled('runner', chosen.exec, tool ?? p), afterTool, { g, p, tool, creditCost, from: p.zone })
})

type Payment = { creditCost?: number | null; tool?: Piece }
function receipt(result: Message, creditCost?: number | null) {
  return creditCost ? joinMessages([result, msg('paid {0}₡', creditCost)]) : result
}

const paidSteal = after('access', 'stealFee', function* ({ g, p }: Access): Flow {
  return yield* g.agenda(p, 'runner')
})

const paidTrash = after('access', 'trashFee', function* ({ g, p }: Access): Flow {
  return yield* follow(g.trash(p, true), trashed, { g, p })
})

const trashed = after('access', 'trashed', function* ({ g, p }: Access): Flow {
  if (p.faceup) g.resources.publish(p, 'Access')
})

const afterSteal = after('access', 'stolen', function* ({ creditCost }: Payment): Flow<Message> {
  return receipt(msg('Stolen'), creditCost)
})

type AccessAction = Access & Payment & { from: Piece['zone'] }
const afterTool = after('access', 'ability', function* ({ g, p, tool, creditCost, from }: AccessAction): Flow<Message> {
  if (from !== 'discard' && p.zone === 'discard') {
    g.flags.accessTrash = (g.flags.accessTrash || 0) + 1
    return yield* follow(g.emit('accessTrash', p), afterTrashEvent, { tool, creditCost })
  }
  if (p.host?.owner === 'runner') return receipt(msg('Hosted on {0}', cardName(title(p.host))), creditCost)
  return receipt(msg('Accessed'), creditCost)
})

const afterTrashEvent = after('access', 'trashEvent', function* ({ tool, creditCost }: Payment): Flow<Message> {
  return receipt(tool ? msg('Trashed with {0}', cardName(title(tool))) : msg('Trashed to Archives'), creditCost)
})
