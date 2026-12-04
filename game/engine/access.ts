import { choiceValue, sourcePiece, type Decision, type Flow, type Piece, type Option } from './api.ts'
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
  automaticHint?: string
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
  yield* g.emit('breach')
  yield* g.emit('accessCount')
  let n = 1 + r.extra + g.mod('access', undefined, 'runner')
  const start = r.accessed
  // A migrated input can reopen the original Archives ordering for this
  // breach only, including when a player rewinds to the suspended question.
  const legacyOrder = server === 'archives' && g.replayRule === 'archives-order'
  let priorAccess: View['priorAccess']
  const visited = new Set<string>()
  if (server === 'archives') {
    g.flags.archivesFlipped = g.corp.discard.filter((c) => !c.faceup).length
    for (const p of g.corp.discard) p.faceup = true
    if (g.flags.archivesFlipped) {
      g.disclose()
      yield* g.emit('archivesFlipped')
    }
  }
  while (!r.ended) {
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
    if (!hidden.length && !visible.length) {
      for (const p of automatic) {
        g.noteAccess(p, server)
        if (p.card.type === 'agenda') yield* accessDecision(g, p)
      }
      if (automatic.length) g.report(
        { kind: 'run', side: 'runner' },
        'Access ' + automatic.length + ' remaining card' + (automatic.length === 1 ? '' : 's') + ' in Archives',
      )
      break
    }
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
      : automatic.length === 1 ? '1 other card resolves automatically.'
      : automatic.length + ' other cards resolve automatically.'
    let i = 0
    if (visible.length + Number(!!hidden.length) > 1) {
      // Root cards have public board slots even while unrezzed. Central
      // contents have neither a known identity nor a selectable slot.
      const options: Option[] = visible.map((p) => ({
        kind: 'choice',
        cardPick: true,
        pickPurpose: 'access',
        card: p.uid,
        ...(p.zone === 'discard' && p.faceup && { pickByTitle: true }),
        ...(p.zone === 'discard' && p.faceup && p.card.type === 'agenda' && {
          pickVerb: archivesStealHint(g, p),
        }),
        ...(isVisible('runner', p) ? { label: title(p), id: p.id } : { label: g.hiddenName(p) }),
      }))
      if (hidden.length)
        options.push({
          kind: 'choice',
          pickPurpose: 'access',
          label: server === 'hq' ? 'Random card from HQ' : 'Next card from R&D',
          [choiceValue]: 'central/' + server,
        })
      const decision: Decision = {
        side: 'runner', phase: 'choice', options, priorAccess,
        prompt: site.label + ' · Choose access ' + (accessed + 1) + (total ? ' of ' + total : ''),
        pickHint: limited ? title(limited) + ' limits you to 1 other card.' : automaticHint,
      }
      // Record each choice against the original menu. Older recordings
      // that stopped to ask for an order still reopen that exact question.
      const selected = independent ? g.effectOrder('runner', () => 0, () => decision) : undefined
      i = selected ?? (yield decision)
    }
    let p = visible[i]
    if (!p) {
      p = hidden[server === 'hq' ? g.random(hidden.length) : 0]
      n--
    }
    visited.add(p.uid + ':' + p.zone)
    priorAccess = yield* g.accessNext(p, { server, index: accessed + 1, total, priorAccess, automaticHint })
    if (r.accessed > before && limited?.uid !== p.uid) r.flags.othersAccessed = 1
  }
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
    g.runner.deck.push(g.runner.deck.shift()!)
  }
  // The cost and its public sources are known. The sampled cards and
  // the identity of the card being accessed may both still be private.
  const cards = n === 1 ? '1 random card' : n + ' random cards'
  g.log('Runner puts ' + cards + ' from grip on the bottom of the stack' + g.resources.attribution(sources))
}

const describeGrip = (n: number) => n ? ' · return ' + n + ' random cards' : ''

function lockHint(g: Match, p: Piece, verb: 'steal' | 'trash') {
  const r = g.run
  if (r?.accessLock) return r.accessLock + ' prevents stealing and trashing this run.'
  const source = g.protectedBy(p)
  if (source) return r?.protectedAccess?.card === p
    ? source + ' prevents stealing or trashing this agenda on this access.'
    : source + ' protects every copy of ' + title(p) + ' for the rest of the run.'
  return 'You can’t ' + verb + ' this card on this access.'
}

function gripHint(g: Match, verb: 'steal' | 'trash', grip: number, sources: Piece[]) {
  const source = sources.map(title).join(', ')
  const cost = grip + ' random cards from your grip'
  return g.runner.hand.length < grip
    ? 'Can’t ' + verb + ' · ' + source + ' requires ' + grip + ' cards in your grip.'
    : source + ' · To ' + verb + ', put ' + cost + ' on the bottom of your stack.'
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
function stealOptions(g: Match, p: Piece, notes: string[]): Option[] {
  const leave: Option = { ...basicAccess('leave'), label: 'Leave card' }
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
  if (extraFees.length) notes.push(extraFees.map(title).join(', ') + ' · +' + (fee - printed) + '₡ to steal.')
  const available = g.money('runner')
  const blocked = d.canSteal?.(g, p) === false
  if (available < fee) notes.push('Can’t steal · need ' + fee + '₡ · ' + available + '₡ available.')
  if (blocked) notes.push(d.stealLabel ? 'Can’t steal · you must ' + d.stealLabel + '.' : lockHint(g, p, 'steal'))
  if (grip > g.runner.hand.length || available < fee || blocked) return [leave]
  const steal: Option = {
    ...basicAccess('steal'),
    creditCost: fee,
    poolAfter: poolAfter(g, 'runner', fee, available),
    label: 'Steal ' + title(p) + (fee ? ' · ' + fee + '₡' : '') + (d.stealLabel ? ' · ' + d.stealLabel : '') + describeGrip(grip),
    exec: function* () {
      payGrip(g, grip, sources)
      yield* g.payFee(fee, fees, 'steal')
      yield* g.agenda(p, 'runner')
    },
  }
  return fee || grip || d.beforeSteal ? [steal, leave] : [steal]
}

function offerAccessAbilities(g: Match, p: Piece, options: Option[], notes: string[]) {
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
      const discounts = fees.map(title)
      if (g.heistEffects?.trashDiscount) discounts.push(g.heistEffects.trashDiscount)
      notes.push(discounts.join(', ') + ' · ' + (change > 0 ? '+' : '') + change + '₡ to trash.')
    }
    const bonus = Math.min(cost, r?.flags.trashCredits || 0)
    const available = g.money('runner', 'trash', p) + bonus
    if (available < cost) notes.push('Trash costs ' + cost + '₡ · ' + available + '₡ available.')
    else options.push({
      ...basicAccess('trash'),
      creditCost: cost - bonus,
      poolAfter: bonus ? undefined : poolAfter(g, 'runner', cost, available),
      label: 'Trash · ' + cost + '₡' + describeGrip(grip),
      exec: function* () {
        payGrip(g, grip, sources)
        if (bonus && r) r.flags.trashCredits -= bonus
        yield* g.fund('runner', cost - bonus, { purpose: 'trash', target: p })
        yield* g.trash(p, true)
        if (p.faceup) g.resources.publish(p, 'Access')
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
        label: option.label + describeGrip(cost),
        pickVerb: option.pickVerb && option.pickVerb + describeGrip(cost),
        exec: () => {
          payGrip(g, cost, sources)
          if (tool.card.type === 'hardware') g.payments.note('usedHardware')
          return use()
        },
      })
    }
  }
}

export function* accessDecision(g: Match, p: Piece, step?: BreachStep): Flow<string> {
  const notes: string[] = []
  const options = stealOptions(g, p, notes)
  offerAccessAbilities(g, p, options, notes)
  if (p.zone === 'discard' && p.faceup && options.length === 1 && !options[0].exec && !g.manualTiming('runner')) {
    if (p.card.type === 'agenda') g.report(
      { kind: 'run', side: 'runner', blockedSteal: p.id },
      title(p) + ' · ' + notes.join(' '),
      'runner',
    )
    return notes.join(' ') || 'Left in Archives'
  }
  const i = yield {
    phase: 'access', side: 'runner', prompt: 'Access · ' + title(p), focus: p, options, priorAccess: step?.priorAccess,
    pickHint: [...notes, step?.automaticHint].filter(Boolean).join(' ') || undefined,
  }
  const chosen = options[i]
  if (!chosen.exec) {
    if (p.card.type === 'agenda') {
      if (!options.some(o => o.access === 'steal')) {
        const reason = notes.join(' ')
        g.logSelection('runner', title(p) + ' · ' + reason)
        return reason
      }
      g.logSelection('runner', 'Runner declines to pay to steal ' + title(p))
    }
    const site = g.servers.find(s => s.root.includes(p))
    return site ? 'Left in ' + site.label + ' root'
      : p.zone === 'hand' ? 'Left in HQ' : p.zone === 'deck' ? 'Left in R&D'
      : p.zone === 'discard' ? 'Left in Archives' : 'Left in place'
  }
  const paid = chosen.creditCost ? ' · paid ' + chosen.creditCost + '₡' : ''
  // Keep the originating effect's attribution when paying an imposed fee.
  // Other access abilities and the ordinary trash are Runner instructions.
  if (chosen[choiceValue] === 'steal') {
    yield* chosen.exec()
    return 'Stolen' + paid
  }
  const from = p.zone
  yield* g.controlled('runner', chosen.exec, chosen[sourcePiece] ?? p)
  if (from !== 'discard' && p.zone === 'discard') {
    g.flags.accessTrash = (g.flags.accessTrash || 0) + 1
    yield* g.emit('accessTrash', p)
    const tool = chosen[sourcePiece]
    return (tool ? 'Trashed with ' + title(tool) : 'Trashed to Archives') + paid
  }
  if (p.host?.owner === 'runner') return 'Hosted on ' + title(p.host) + paid
  return 'Accessed' + paid
}
