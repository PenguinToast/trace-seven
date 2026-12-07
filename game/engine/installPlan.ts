import { InvalidInstall } from './errors.ts'
import { after, follow, question, request } from './effects.ts'
import { appendLabel, cardName, joinMessages, msg, serverName, type Message } from './messages.ts'
import type { Side } from '../types.ts'
import { promptFields, type Decision, type Flow, type Game, type Option, type Piece, type Site } from './api.ts'
import type { Match } from './match.ts'
import { action, def, priced, sub, title } from './pieces.ts'
import { central } from './state.ts'
import { creditSources, poolAfter } from './payments.ts'

export { InvalidInstall }

type InstallPlan = { incoming: string; site: Site; replacing: Piece[] }
export type InstallState = {
  lastRemote: number
  pending: Set<Site>
  plan?: InstallPlan
}

export const canHostOnIce = (ice: Piece) => !ice.rezzed || !def(ice).noHost

function baseInstallCost(g: Game, p: Piece, server?: string) {
  if (p.owner === 'runner')
    return (p.card.cost ?? 0) + g.mod('installCost', p) + (def(p).cost?.(g, p) ?? 0)
  const iceTax = p.card.type === 'ice' ? g.servers.find((s) => s.id === server)?.ice.length ?? 0 : 0
  return iceTax + g.mod('installCost', p)
}

export function installFee(g: Game, p: Piece, discount = 0, server?: string) {
  const perProgram = def(p).discountPerProgram
  if (perProgram) for (const q of g.rig) if (q.faceup) discount += perProgram(q)
  return Math.max(0, baseInstallCost(g, p, server) - discount)
}

export function destinations(g: Game, p: Piece) {
  const local = ['asset', 'agenda'].includes(p.card.type)
  const limit = g.mod('remoteLimit') || Infinity
  return [
    ...g.servers.filter((s) => !local || !central(s.id)),
    ...(g.servers.length - 3 < limit ? [{ id: 'new', label: 'New remote' }] : []),
  ].filter((t) => def(p).location?.(t.id) ?? true)
}

function installHosts(g: Game, p: Piece) {
  if (p.host && p.zone !== 'hosted') return []
  return g.rig.filter((h) => h.faceup && h !== p && (def(h).hostDiscount?.(g, h, p) ?? 0) > 0)
}

// The drag quote and the actual choice use the same affordable hosts.
export function affordableHosts(g: Match, p: Piece, discount = 0) {
  return installHosts(g, p).filter(h => affordableInstall(g, p, discount + def(h).hostDiscount!(g, h, p)))
}

export function affordableInstall(g: Match, p: Piece, discount: number, removed?: Piece[]) {
  const money = g.money(p.owner, 'install', p)
  if (money < installFee(g, p, discount)) return false
  if (p.card.type !== 'program' || discount === Infinity) return true
  const available = g.maxMemory() - (p.card.memory ?? 0) - (p.host?.card.memory ?? 0)
  if (available < 0) return false
  if (!removed && g.memory() <= available) return true

  // Trashed programs do not contribute stored credits (Cezve) or
  // install discounts (Principia). Find the most funding we can retain
  // within the remaining memory, without changing the live rig.
  let needed = baseInstallCost(g, p) - money - discount
  const sources = g.sources('runner', 'install', p)
  const best = new Array<number>(available + 1).fill(0)
  for (const q of g.rig) {
    if (!q.faceup || q.card.type !== 'program') continue
    const hosted = sources.includes(q) ? q.counters.credit : 0
    needed += hosted
    const value = hosted + (def(p).discountPerProgram?.(q) ?? 0)
    if (!value || removed?.includes(q) || (q.host && removed?.includes(q.host))) continue
    const size = q.card.memory ?? 0
    for (let n = available; n >= size; n--) best[n] = Math.max(best[n], best[n - size] + value)
  }
  return best[available] >= needed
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
    const needsMemory = p.card.type === 'program' && g.memory() + (p.card.memory ?? 0) > g.maxMemory()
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

// A single eligible card can install without opening the picker. Give
// the player its name and the quoted cost before they use the host.
export function hostedInstallLabel(g: Game, host: Piece, discount: number, activation = 0) {
  const choices = hostedInstallChoices(g, host, discount, activation)
  const price = (cost: Message) => activation ? msg('{0}₡ + {1}', activation, cost) : cost
  if (!choices.length) return joinMessages([msg('Pay {0}₡', activation), msg('No card can be installed now')])
  if (choices.length > 1) return joinMessages([msg('Install a hosted card'), price(msg('install cost'))])
  const [card] = choices
  const option = action('select', cardName(title(card)), card)
  quoteInstall(g, option, card, discount)
  return joinMessages([msg('Install {0}', cardName(title(card))),
    price(option.installCost === undefined ? msg('install cost') : msg('{0}₡', option.installCost))])
}

function quoteServerInstall(g: Game, a: Option, p: Piece, server: string, fee: number, split = false) {
  const zone = p.card.type === 'ice' ? 'ice' : 'root'
  if (!g.servers.find((s) => s.id === server)?.[zone].length) return
  const minimum =
    zone === 'ice' && fee > g.corp.credits ? Math.max(0, fee - g.money('corp', 'install', p)) : 0
  a.serverInstall = { server, zone, minimum }
  if (!split) a.serverInstall.cost = fee
  const replacing = conflicts(g, p, server)
  if (replacing.length) {
    a.replaces = replacing.map(title)
    a.serverInstall.required = replacing.map((q) => q.uid)
  }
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
  if (uids.length < quote.minimum)
    throw new InvalidInstall('Trash at least ' + quote.minimum + ' ice to afford this install')
  const available = new Map(site[quote.zone].map((p) => [p.uid, p]))
  const replacing: Piece[] = []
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
  return { incoming, site, replacing }
}

function freeDestination(option: Option) {
  return !option.serverInstall && option.installCost === 0
}

type Destination = {
  g: Game; p: Piece; question: Message; sites: { id: string; label: string }[]
  discount: number; split: boolean
}
const destination = question('install', 'destination',
  ({ g, p, question, sites, discount, split }: Destination): Decision => {
    const options = sites.map((site) => {
      const a = action('choice', serverName(site.label), undefined, undefined, site.id)
      a.pickPurpose = 'install'
      quoteInstall(g, a, p, discount, site.id, split)
      return a
    })
    return { side: p.owner, phase: 'choice', ...promptFields(question), focus: p, options }
  })

const selectedDestination = after('install', 'selected-destination',
  function* ({ sites }: Destination, index: number): Flow<string> { return sites[index].id })

export function* installDestination(
  g: Game,
  p: Piece,
  question: Message,
  sites: { id: string; label: string }[],
  discount = 0,
  split = false,
): Flow<string> {
  const data = { g, p, question, sites, discount, split }
  const menu = () => destination.open(data)
  // Even the sole legal destination can offer a choice to trash old cards.
  const direct = sites.length === 1 && freeDestination(menu().options[0])
    ? g.effectOrder(p.owner, () => 0, menu) : undefined
  if (direct !== undefined) return sites[direct].id
  return yield* follow(request(destination, data), selectedDestination, data)
}

export function canInstall(g: Match, p: Piece, discount = 0) {
  if (['event', 'operation', 'identity'].includes(p.card.type)) return false
  if (def(p).hostIce && !g.servers.some((s) => s.ice.some(canHostOnIce))) return false
  if ((p.card.memory ?? 0) > g.maxMemory()) return false
  if (p.owner === 'corp' && !g.destinations(p).length) return false
  const hosted =
    p.owner === 'runner'
      ? Math.max(0, ...installHosts(g, p).map((h) => def(h).hostDiscount!(g, h, p)))
      : 0
  return affordableInstall(g, p, discount + hosted) && (def(p).canPlay?.(g, p) ?? true)
}

export function offerInstalls(g: Match, side: Side, p: Piece, add: (a: Option) => void) {
  if (side === 'runner') {
    const a = action('play', msg('Install {0}', cardName(title(p))), p, () => g.install(p))
    const hosts = affordableHosts(g, p)
    const fee = installFee(g, p)
    if (hosts.length && fee) {
      a.creditCost = fee
      a.pickVerb = 'Install'
      appendLabel(a, msg('Choose where to install'))
    } else priced(a, fee)
    const replacing = conflicts(g, p)
    if (replacing.length) a.replaces = replacing.map(title)
    else if (hosts.length)
      a.rigHosts = hosts.map(h => ({ uid: h.uid, cost: installFee(g, p, def(h).hostDiscount!(g, h, p)) }))
    else if (def(p).hostIce)
      a.iceHosts = g.servers.flatMap(s => s.ice.filter(canHostOnIce).map(ice => ice.uid))
    add(a)
    return
  }
  for (const s of g.destinations(p)) {
    const fee = installFee(g, p, 0, s.id)
    const a = priced(action('play', joinMessages([msg('Install {0}', cardName(title(p))), serverName(s.label)], ' → '), p, () => g.install(p, s.id), s.id), fee)
    quoteServerInstall(g, a, p, s.id, fee)
    add(a)
  }
}
