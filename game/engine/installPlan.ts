import { nativeActions } from './native.ts'
import { nativeIceCosts, nativeProgramFunding, nativeReplacements } from './nativeActions.ts'
import { installKey, installHostUid, type InstallLocation, type InstallServer } from './installLocation.ts'
import { needPayment, sourcedReason } from './requirements.ts'
import { programMemory } from './memory.ts'
import { InvalidInstall } from './errors.ts'
import { chooseInstallDestination, describe, installTerms } from './actionTerms.ts'
import { offer, type Offer } from './effects.ts'
import { appendLabel, cardName, joinMessages, msg, serverName, type Message } from './messages.ts'
import type { Side } from '../types.ts'
import { promptFields, type Decision, type ModifierObserver, type Game, type Option, type Piece, type Site } from './api.ts'
import type { Match } from './match.ts'
import type { ProgramInstall } from '../programInstall.ts'
import { immuneToTrash, action, def, priced, printed, sub, title, discountFunding } from './pieces.ts'
import { central } from './state.ts'
import { addedCost, collectPrice, grantedAdjustment, menuPrice, quotePrice, type PricePart } from './priceDetails.ts'
import { creditSources, money, poolAfter } from './payments.ts'

export { InvalidInstall }

type InstallPlan = { incoming: string; site: Site; replacing: Piece[] }
export type InstallState = {
  lastRemote: number
  pending: Set<Site>
  reviewPrograms?: true
  programTarget?: { incoming: string; target: string }
  plan?: InstallPlan
}

export const canHostOnIce = (ice: Piece, incoming?: Piece) => ice.rezzed ? !def(ice).noHost : !incoming || !def(incoming).hostRezzedIce

// A facedown Corp card's printed rez cost is never part of its install fee.
function printedInstallCost(g: Game, p: Piece, server?: string) {
  if (p.card.type === 'ice' && g.mod('freeIceInstall', p)) return 0
  if (p.owner === 'runner') return p.card.cost ?? 0
  return p.card.type === 'ice' ? g.servers.find(s => s.id === server)?.ice.length ?? 0 : 0
}

function installModifiers(g: Game, p: Piece, observe?: ModifierObserver) {
  const intrinsic = p.owner === 'runner' ? def(p).cost?.(g, p) ?? 0 : 0
  if (intrinsic) observe?.(p, intrinsic)
  return intrinsic + g.mod('installCost', p, undefined, observe)
}

// CR 1.16.5. Infinity waives all costs. A waiver of only the main
// install cost leaves additional costs in force.
export const waiveInstallCost = (g: Game) => g.cardPoolVersion >= 6 ? Number.MAX_SAFE_INTEGER : Infinity

function installTax(g: Game, p: Piece, server?: string, observe?: ModifierObserver) {
  if (p.owner === 'runner') return g.mod('additionalInstallCost', p, undefined, observe) + g.mod('totalInstallCost', p, undefined, observe)
  let tax = 0
  if (p.owner === 'corp' && server) for (const q of g.rig) {
    if (def(q).taxChosenServer && q.marks['server:' + server]) { tax++; observe?.(q, 1) }
  }
  return tax
}

const additionalInstall = (g: Game, p: Piece, server?: string) =>
  g.cardPoolVersion >= 6 ? Math.max(0, installTax(g, p, server)) : 0

function installAdjustment(g: Game, p: Piece, observe?: ModifierObserver, server?: string) {
  const outerTax = p.card.type === 'ice' && server && !p.marks.innermostInstall && g.servers.find(s => s.id === server)?.ice.length &&
    (g.cardPoolVersion < 6 || !g.mod('freeIceInstall', p))
    ? g.mod('outerIceTax', p, undefined, observe) : 0
  const tax = outerTax + installTax(g, p, server, observe)
  const perProgram = def(p).discountPerProgram
  let reduction = 0
  if (perProgram) for (const q of g.rig) if (q.faceup) reduction += perProgram(q)
  if (reduction) observe?.(p, -reduction)
  return installModifiers(g, p, observe) - reduction + tax
}

// Program review needs the unfloored amount when it removes a discount.
function installPrice(g: Game, p: Piece, discount: number, server?: string) {
  if (installHostUid(server)) return 0
  return printedInstallCost(g, p, server) + installAdjustment(g, p, undefined, server) - discount
}

export function installFee(g: Game, p: Piece, discount = 0, server?: string) {
  return discount === Infinity ? 0 : Math.max(additionalInstall(g, p, server), installPrice(g, p, discount, server))
}

const installQuote = (g: Game, p: Piece, discount = 0, server?: string) =>
  menuPrice(g, p, printedInstallCost(g, p, server), observe => installAdjustment(g, p, observe, server),
    installHostUid(server) ? Infinity : discount, additionalInstall(g, p, server))

export function quoteInstallFee(g: Match, p: Piece, discount: number, server?: string, host?: PricePart) {
  const base = printedInstallCost(g, p, server)
  const cause = g.resources.grantedBy(p)
  if (discount === Infinity) return quotePrice(base, [grantedAdjustment(cause, -base)])
  const { parts } = collectPrice(g, p.owner === 'runner' ? p : undefined, observe => installAdjustment(g, p, observe, server))
  if (host) parts.push(host)
  // The chosen host's reduction is already included in the offer.
  const granted = discount + (host?.amount ?? 0)
  if (granted) parts.push(grantedAdjustment(cause, -granted))
  return quotePrice(base, parts, additionalInstall(g, p, server))
}

export function iceHost(g: Game, id: string) {
  const uid = installHostUid(id)
  if (uid) return g.installed('corp').find(t => t.uid === uid && t.rezzed)
}

function destinationName(g: Game, site: InstallLocation) {
  const host = 'hostUid' in site && iceHost(g, installKey(site))
  return host ? joinMessages([msg('Host'), cardName(host), serverName(site.label)]) : serverName(site.label)
}

export function installServers(g: Game, p: Piece): InstallServer[] {
  const local = p.card.type === 'asset' || p.card.type === 'agenda'
  const limit = g.mod('remoteLimit') || Infinity
  return [
    ...g.servers.filter(s => !local || !central(s.id)),
    ...(g.servers.length - 3 < limit ? [{ id: 'new', label: 'New remote' }] : []),
  ].filter(s => def(p).location?.(s.id) ?? true)
}

export function destinations(g: Game, p: Piece): InstallLocation[] {
  const sites = installServers(g, p)
  const ice = p.card.type === 'ice'
  // A card required to occupy a particular server cannot satisfy that
  // requirement by sitting on another card, even in that server.
  if (def(p).location || !ice && p.card.type !== 'asset' && p.card.type !== 'agenda') return sites
  const hosts = g.servers.flatMap(s => s.root.filter(t => {
    if (!t.rezzed) return false
    const d = def(t)
    return ice ? d.installsIceOnSelf?.(p) :
      d.installLocalOnSelf && d.hosts?.accepts?.(p.card, t.card) !== false &&
        g.hosted(t).length < (d.hosts?.limit ?? Infinity)
  }).map(t => ({ hostUid: t.uid, label: s.label })))
  if (!hosts.length) return sites
  // Preserve the original menu order, including the last new-remote offer.
  const last = sites.at(-1)?.id === 'new' ? [sites.pop()!] : []
  return [...sites, ...hosts, ...last]
}

// Replacements leave play before payment. Their credits cannot fund the
// incoming card, whether the replacement is mandatory or voluntary.
export function canFundRootInstall(g: Game, p: Piece, fee: number, replacing: Piece[]) {
  return fee <= g.corp.credits || fee <= money(g, 'corp', 'install', p, replacing)
}

// Keep the cheapest legal install and its bulk review on the same
// positional-cost curve. Only the final ice can remove an outer-ice tax.
function iceCosts(fee: number, count: number, removable: number, free: boolean, tax: number,
  floor: number, available: number) {
  if (nativeActions) return nativeIceCosts(fee, count, removable, free, tax, floor, available)
  const cheapest = Math.max(floor, fee - (free ? 0 : removable) - (removable === count ? tax : 0))
  let minimum = Math.max(0, fee - available)
  if (tax && minimum > count && minimum <= count + tax) minimum = count
  return { cheapest, minimum, empty: Math.max(floor, fee - count - tax) }
}

// Installing ice may include trashing existing ice first. Only the
// untrashable defenders impose an unavoidable positional surcharge.
export function affordableSite(g: Game, p: Piece, id: string, discount = 0, fee?: number) {
  if (discount === Infinity) return true
  const price = fee ?? installFee(g, p, discount, id)
  if (price <= g.corp.credits) return true
  if (p.card.type !== 'ice') return canFundRootInstall(g, p, price, conflicts(g, p, id))
  const row = g.servers.find(s => s.id === id)?.ice
  let minimum = price
  if (row && row.length) {
    const removable = row.filter(i => !immuneToTrash(i)).length
    const tax = removable === row.length && !p.marks.innermostInstall ? g.mod('outerIceTax', p) : 0
    minimum = iceCosts(price, row.length, removable, !!g.mod('freeIceInstall', p), tax,
      additionalInstall(g, p, id), g.corp.credits).cheapest
  }
  return minimum <= g.corp.credits || minimum <=
    g.money('corp', 'install', p.snapshot({ marks: { ...p.marks, ['installing:' + id]: 1 } }))
}

// A host can gain a subtype from another installed card. The condition
// applies when choosing the host, including when moving an attachment.
// Earlier games offered hosts according to their printed subtypes alone.
export function attachmentHost(g: Game, p: Piece, h: Piece) {
  if (!h.faceup) return false
  const accepts = def(p).attachesTo
  return !!accepts && accepts(type => g.timingVersion < 11
    ? h.card.subtypes.includes(type)
    : g.subtype(h, type))
}

function installHosts(g: Game, p: Piece) {
  if (p.host && p.zone !== 'hosted') return []
  const d = def(p)
  if (d.hostIce) return []
  return g.rig.filter(h => h.faceup && h !== p && (d.requiresRigHost
    ? attachmentHost(g, p, h)
    : def(h).programHost?.(g, h, p) || (def(h).hostDiscount?.(g, h, p) ?? 0) > 0))
}

function hostDiscount(g: Game, p: Piece) {
  return p.owner === 'runner' ? Math.max(0, ...installHosts(g, p).map(h => (def(h).hostDiscount?.(g, h, p) ?? 0))) : 0
}

// The drag quote and the actual choice use the same affordable hosts.
export function affordableHosts(g: Match, p: Piece, discount = 0) {
  return installHosts(g, p).filter(h => !installFundingReason(g, p, discount + (def(h).hostDiscount?.(g, h, p) ?? 0), undefined, h))
}

export function affordableInstall(g: Game, p: Piece, discount: number, removed?: Piece[]) {
  return !installFundingReason(g, p, discount, removed)
}

function programRows(g: Game, p: Piece, discount: number, programs: Piece[]): ProgramInstall['programs'] {
  const sources = (g.flags.noSpend || g.run?.flags.noSpend) ? [] : creditSources(g, 'runner', 'install', p)
  const perProgram = discount === Infinity ? undefined : def(p).discountPerProgram
  return programs.map(q => ({
    uid: q.uid, ...(q.host && { host: q.host.uid }), memory: programMemory(g, q),
    discount: perProgram?.(q) ?? 0, credits: sources.includes(q) ? q.counters.credit : 0,
  }))
}

// Trashed programs take their stored credits and install discounts with
// them. The picker can still trash further programs to satisfy the MU cap.
function programFunds(g: Game, p: Piece, discount: number, available: number, removed: Piece[],
  host: Piece | undefined, review?: { programs: Piece[]; credits: number }) {
  const programs = review?.programs ?? g.rig.filter(q => q.faceup && q.card.type === 'program')
  const rows = programRows(g, p, discount, programs)
  const credits = review?.credits ?? g.money(p.owner, 'install', p)
  const shortfall = printedInstallCost(g, p) + installModifiers(g, p) + installTax(g, p) - credits - discount
  const excluded = new Set(removed.map(q => q.uid))
  if (nativeActions) {
    const { funded, targets } = nativeProgramFunding(available, shortfall, rows, excluded, host?.uid, !!review)
    return { funded, targets: targets.map(i => programs[i]) }
  }

  const needed = rows.reduce((n, q) => n + q.credits, shortfall)
  function canFund(gone: Set<string>) {
    for (const uid of gone) for (const q of rows) if (q.host === uid) gone.add(q.uid)
    if (host && gone.has(host.uid)) return false
    const best = new Array<number>(available + 1).fill(0)
    for (const q of rows) {
      const value = q.credits + q.discount
      if (!value || gone.has(q.uid)) continue
      for (let n = available; n >= q.memory; n--)
        best[n] = Math.max(best[n], best[n - q.memory] + value)
    }
    return best[available] >= needed
  }
  if (!review) return { funded: canFund(excluded), targets: [] }
  const targets = programs.filter(q => q !== host && !excluded.has(q.uid) && canFund(new Set(excluded).add(q.uid)))
  return { funded: false, targets }
}

function installFundingReason(g: Game, p: Piece, discount: number, removed?: Piece[], host = p.host) {
  const quote = installQuote(g, p, discount)
  const short = needPayment(g, p.owner, quote.cost, 'install', p)
  if (short) return addedCost(quote.parts, undefined, short)
  if (p.card.type !== 'program' || discount === Infinity) return
  const available = g.maxMemory() - programMemory(g, p, host) - (host ? programMemory(g, host) : 0)
  if (available < 0) return msg('Exceeds your memory limit.')
  if (!removed && g.memory() <= available) return
  if (!programFunds(g, p, discount, available, removed ?? [], host).funded)
    return msg('You cannot afford the install after freeing memory.')
}

// Quote prices, discounts and credits once for the whole picker. Each
// candidate then excludes itself and every program leaving with its host.
export function programTrashChoices(g: Game, p: Piece, discount: number, replacing: Piece[] = []) {
  const recheck = def(p).discountPerProgram || g.rig.some(q => q.counters.credit && def(q).creditFor)
  if (!recheck || discount === Infinity)
    return g.rig.filter(q => printed(q)?.type === 'program' && q !== p.host && !replacing.includes(q))
  const host = p.host
  const programs = g.rig.filter(q => q.faceup && q.card.type === 'program')
  if (!programs.some(q => q !== host && !replacing.includes(q))) return []
  const available = g.maxMemory() - programMemory(g, p, host) - (host ? programMemory(g, host) : 0)
  const credits = g.money(p.owner, 'install', p)
  if (available < 0 || installQuote(g, p, discount).cost > credits) return []
  return programFunds(g, p, discount, available, replacing, host, { programs, credits }).targets
}

// Preview the offer before a host is chosen. The actual trash decision
// uses the chosen host and the effective discount, and rechecks every target.
function programReview(g: Game, a: Option, p: Piece, discount: number) {
  if (p.card.type !== 'program') return
  const bestDiscount = discount + hostDiscount(g, p)
  const targets = programTrashChoices(g, p, bestDiscount)
  if (g.memory() + programMemory(g, p) > g.maxMemory()) a.programInstall = 'required'
  else if (targets.length) a.programInstall = 'optional'
  if (targets.length && a.kind === 'play') a.programTargets = targets.map(q => q.uid)
}

export function validateProgramReview(a: Pick<Option, 'programInstall' | 'card' | 'programTargets'>, review: true | string) {
  if (!a.programInstall || review !== true && (!a.card || !a.programTargets?.includes(review)))
    throw new InvalidInstall('Invalid install plan')
}

export function programInstallQuote(g: Match, p: Piece, discount: number): ProgramInstall {
  return {
    memory: g.memory() + programMemory(g, p), maxMemory: g.maxMemory(),
    cost: discount === Infinity ? 0 : installPrice(g, p, discount),
    credits: g.money('runner', 'install', p),
    programs: programRows(g, p, discount, g.rig.filter(q => printed(q)?.type === 'program')),
  }
}

export function conflicts(g: Game, p: Piece, server?: string): Piece[] {
  if (p.owner === 'runner')
    return g.rig.filter(
      (old) =>
        old.faceup && old !== p && ((p.card.unique && p.id === old.id) || (sub(p, 'console') && sub(old, 'console'))),
    )
  if (p.card.type === 'ice') return []
  return (
    g.servers
      .find((s) => s.id === server)
      ?.root.filter(
        (old) =>
          (old.card.type !== 'upgrade' && p.card.type !== 'upgrade') ||
          (sub(old, 'region') && sub(p, 'region')),
      ) ?? []
  )
}

export function quoteInstall(g: Game, a: Option, p: Piece, discount: number, server?: string, split = false) {
  if (p.owner === 'corp' && server) {
    const fee = installFee(g, p, discount, server)
    quoteServerInstall(g, a, p, server, fee, split)
    if (!split) a.installCost = fee
    return
  }
  programReview(g, a, p, discount)
  const replacing = conflicts(g, p, server)
  if (replacing.length) a.replaces = replacing.map(title)
  if (discount === Infinity) {
    a.installCost = 0
    return
  }
  // Wait for the destination or host if it changes the price.
  if (p.owner === 'corp' && p.card.type === 'ice') return
  const fee = installFee(g, p, discount, server)
  if (p.owner === 'runner') {
    if (fee && installHosts(g, p).length) return
    const needsMemory = p.card.type === 'program' && g.memory() + programMemory(g, p) > g.maxMemory()
    if (def(p).discountPerProgram && needsMemory) return
    if (fee && p.card.type === 'program' && !needsMemory && !replacing.length)
      a.poolAfter = poolAfter(g, 'runner', fee, g.money('runner', 'install', p))
  }
  a.installCost = fee
}

// Both the Smart stop and the quote must account for the activation
// cost before treating a faceup hosted card as an install candidate.
export function hostedInstallChoices(g: Game, host: Piece, discount: number, activation = 0) {
  return g.hosted(host).filter(q => {
    if (!g.canInstall(q, discount)) return false
    if (!activation) return true
    // The activation and install may draw on different sources. Count
    // credits available to both payments just once.
    const forInstall = creditSources(g, 'runner', 'install', q)
    const exclusive = creditSources(g, 'runner', '').filter(p => !forInstall.includes(p))
    const shared = Math.max(0, activation - exclusive.reduce((n, p) => n + p.counters.credit, 0))
    return g.canInstall(q, discount - shared)
  })
}

export function hostedInstallTerms(activation = 0, card?: Piece, price?: number) {
  const effect = card ? msg('Install {0}', cardName(card)) : msg('Install a hosted card')
  const install = price === undefined ? msg('install cost') : msg('{0}₡', price)
  const cost = activation ? msg('{0}₡ + {1}', activation, install) : install
  return { effect, cost, cue: 'install' as const }
}

// A single eligible card can install without opening the picker. Give
// the player its name and the quoted cost before they use the host.
export function hostedInstallOffer(g: Game, host: Piece, discount: number,
  { activation = 0, oncePerTurn = false }: { activation?: number; oncePerTurn?: boolean },
) {
  const choices = hostedInstallChoices(g, host, discount, activation)
  const label = (effect: Message, cost: Message) => {
    const offer = joinMessages([effect, cost])
    return oncePerTurn ? joinMessages([offer, msg('once per turn')]) : offer
  }
  if (!choices.length) {
    const effect = msg('Pay {0}₡', activation)
    const warning = msg('No card can be installed now')
    return describe(label(effect, warning), {
      effect, detail: oncePerTurn ? joinMessages([msg('Once per turn'), warning]) : warning,
    })
  }
  const card = choices.length === 1 ? choices[0] : undefined
  let price: number | undefined
  if (card) {
    const option = action('select', cardName(card), card)
    quoteInstall(g, option, card, discount)
    price = option.installCost
  }
  const { effect, cost, cue } = hostedInstallTerms(activation, card, price)
  const detail = oncePerTurn ? [msg('Once per turn')] : []
  if (activation && price !== undefined) detail.push(msg('{0}₡ to use the ability + {1}₡ to install.', activation, price))
  return describe(label(effect, cost), {
    effect, cue, cost: activation && price !== undefined ? msg('Pay {0}₡ total', activation + price) : cost,
    ...(detail.length && { detail: joinMessages(detail) }),
  })
}

function quoteServerInstall(g: Game, a: Option, p: Piece, server: string, fee: number, split = false) {
  const zone = p.card.type === 'ice' ? 'ice' : 'root'
  const row = g.servers.find(s => s.id === server)?.[zone]
  if (!row?.length || row.some(immuneToTrash)) return
  // With an outer-ice tax, removing the last defender also eliminates
  // that tax. Preserve the ordinary linear quote for the other cases.
  const tax = g.cardPoolVersion >= 6 && zone === 'ice' && fee > row.length &&
    !p.marks.innermostInstall ? g.mod('outerIceTax', p) : 0
  const available = zone === 'ice' && fee > g.corp.credits
    ? g.money('corp', 'install', p.snapshot({ marks: { ...p.marks, ['installing:' + server]: 1 } }))
    : g.corp.credits
  const costs = zone === 'ice' ? iceCosts(fee, row.length, row.length, false, tax,
    fee && !split ? additionalInstall(g, p, server) : 0, available) : undefined
  const replacing = conflicts(g, p, server)
  if (replacing.length) a.replaces = replacing.map(title)
  // A bulk plan can trash any subset of the row. Use the step-by-step
  // picker instead if the choice changes which credits remain available.
  if (zone === 'root' && !canFundRootInstall(g, p, fee, row)) return
  a.serverInstall = { server, zone, minimum: costs?.minimum ?? 0 }
  if (!split) a.serverInstall.cost = fee
  if (costs && fee && !split && costs.empty !== Math.max(0, fee - row.length))
    a.serverInstall.emptyCost = costs.empty
  if (replacing.length) a.serverInstall.required = replacing.map((q) => q.uid)
}

export function planServerInstall(g: Game, current: Decision, a: Option, uids: string[]): InstallPlan {
  const quote = a.serverInstall
  const incoming = a.card ?? current.focus?.uid
  const site = g.servers.find((s) => s.id === quote?.server)
  if (
    current.side !== 'corp' ||
    !quote ||
    !incoming ||
    !site ||
    !Array.isArray(uids) ||
    uids.length > site[quote.zone].length
  )
    throw new InvalidInstall('Invalid install plan')
  return { incoming, site, replacing: serverReplacements(quote, site[quote.zone], uids) }
}

export function serverReplacements<T extends { uid: string }>(
  quote: NonNullable<Option['serverInstall']>, cards: T[], uids: string[],
) {
  if (nativeActions) return nativeReplacements(cards, uids, quote.required ?? [], quote.minimum)
  if (uids.length < quote.minimum)
    throw new InvalidInstall('Trash at least ' + quote.minimum + ' ice to afford this install')
  const available = new Map(cards.map((p) => [p.uid, p]))
  const replacing: T[] = []
  // The manual flow starts with mandatory replacements in root order.
  // Keep the same trash order regardless of where they occur in the plan.
  const required = quote.required ?? []
  for (const uid of required) {
    if (!uids.includes(uid)) throw new InvalidInstall('Include every card this install replaces')
    replacing.push(available.get(uid)!)
  }
  for (const uid of uids) {
    const p = available.get(uid)
    if (!p) throw new InvalidInstall('Choose distinct cards from the same server and zone')
    available.delete(uid)
    if (!required.includes(uid)) replacing.push(p)
  }
  return replacing
}

function freeDestination(option: Option) {
  return !option.serverInstall && option.installCost === 0
}

export function installDestination(
  g: Game,
  p: Piece,
  question: Message,
  sites: InstallLocation[],
  discount = 0,
  split = false,
): Offer<string> {
  sites = sites.filter(site => affordableSite(g, p, installKey(site), discount))
  const menu = (): Decision => {
    const options = sites.map((site) => {
      const id = installKey(site)
      const a = action('choice', destinationName(g, site), undefined, undefined, id)
      a.pickPurpose = 'install'
      quoteInstall(g, a, p, discount, id, split)
      return a
    })
    return { side: p.owner, phase: 'choice', ...promptFields(question), focus: p, options }
  }
  return offer(menu, (index, d) => d.options[index].server!, () => {
    // No valid site in the caller's restricted set. Do not redirect the
    // install to an unrestricted server or open a decision with no options.
    if (!sites.length) return { value: '' }
    if (sites.length !== 1 || !freeDestination(menu().options[0])) return
    if (!g.manualTiming(p.owner)) return { value: installKey(sites[0]) }
  })
}

export function canInstall(g: Match, p: Piece, discount = 0) {
  return !installReason(g, p, discount)
}

export function installReason(g: Game, p: Piece, discount = 0) {
  if (g.run?.flags.noInstall || p.owner === 'runner' && (g.flags.noRunnerInstall || g.mod('blockInstall', p))) return msg('This card cannot be installed.')
  if (p.card.type === 'resource' && !g.subtype(p, 'virtual') && g.mod('virtualResources')) return msg('Virtual resources only')
  if (p.card.type === 'ice' && g.mod('noIceInstall', p)) return msg('This card cannot be installed.')
  if (['event', 'operation', 'identity'].includes(p.card.type)) return msg('This card cannot be installed.')
  if (def(p).hostIce && !g.servers.some((s) => s.ice.some(i => canHostOnIce(i, p))))
    return sourcedReason(g, msg('No eligible ice'), g.servers.flatMap(s => s.ice))
  if (def(p).requiresRigHost && !installHosts(g, p).length) return msg('No eligible installed card')
  const memory = programMemory(g, p)
  if (memory > 0 && memory > g.maxMemory()) return msg('Exceeds your memory limit.')
  if (p.owner === 'corp' && !g.destinations(p).some(s => affordableSite(g, p, installKey(s), discount))) return msg('No eligible server.')
  return def(p).playRestriction?.(g, p) ?? installFundingReason(g, p, discount + hostDiscount(g, p) + discountFunding(g, p))
}

function runnerPrice(g: Game, p: Piece, hosts = installHosts(g, p)) {
  const quote = installQuote(g, p)
  return { quote, fee: quote.cost, chooseHost: !!quote.cost && hosts.length > 0 }
}

// Affordability can use the best discount. Until a destination is
// chosen, the caption must not promise a host- or server-specific price.
export function pendingInstallTerms(g: Game, p: Piece) {
  if (p.owner === 'corp') return installTerms(p.card.type === 'ice' ? undefined : installFee(g, p))
  const { fee, chooseHost } = runnerPrice(g, p)
  return installTerms(fee, chooseHost)
}

export function offerInstalls(g: Match, side: Side, p: Piece, add: (a: Option) => void) {
  if (side === 'runner') {
    const a = action('play', msg('Install {0}', cardName(p)), p, () => g.install(p))
    programReview(g, a, p, 0)
    const hosts = affordableHosts(g, p)
    const { fee, chooseHost, quote } = runnerPrice(g, p, hosts)
    if (quote.added) a.costExplanation = addedCost(quote.parts)
    if (chooseHost) {
      a.creditCost = fee
      a.pickVerb = 'Install'
      appendLabel(a, chooseInstallDestination)
    } else priced(a, fee)
    const replacing = conflicts(g, p)
    if (replacing.length) a.replaces = replacing.map(title)
    else if (hosts.length)
      a.rigHosts = hosts.map(h => ({ uid: h.uid, cost: installFee(g, p, (def(h).hostDiscount?.(g, h, p) ?? 0)) }))
    else if (def(p).hostIce)
      a.iceHosts = g.servers.flatMap(s => s.ice.filter(i => canHostOnIce(i, p)).map(ice => ice.uid))
    add(a)
    return
  }
  for (const s of g.destinations(p)) {
    const id = installKey(s)
    const quote = installQuote(g, p, 0, id)
    const fee = quote.cost
    if (!affordableSite(g, p, id, 0, fee)) continue
    const a = priced(action('play', joinMessages([msg('Install {0}', cardName(p)), destinationName(g, s)], ' → '), p, () => g.install(p, id), id), fee)
    if (quote.added) a.costExplanation = addedCost(quote.parts)
    quoteServerInstall(g, a, p, id, fee)
    add(a)
  }
}
