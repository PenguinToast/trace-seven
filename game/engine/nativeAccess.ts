// One numeric command per rule in rust/engine/src/access. Pass only
// current facts, never a hidden card ID. Finish all effect callbacks
// before writing scratch and copy results before the next command.
import type { BreachStep } from './access.ts'
import type { Piece } from './api.ts'
import { nativeAccess } from './native.ts'
import { def } from './pieces.ts'

const operations = { quota: 1, candidates: 2, order: 3, select: 4, advance: 5, steal: 6, trash: 7,
  mandatory: 8, outcome: 9, archives: 10 }
const scratch = nativeAccess && new Float64Array(128)
function buffer(length: number) {
  return scratch && length <= scratch.length ? scratch : new Float64Array(length)
}
function run(op: keyof typeof operations, words: Float64Array, length: number) {
  if (nativeAccess!(operations[op], words, length)) throw Error('Invalid access command ' + op)
}

export function quota(grant: number, extra: number, runGrant: number, modifier: number) {
  if (!nativeAccess) return 1 + grant + extra + runGrant + modifier
  const words = buffer(4)
  words[0] = grant
  words[1] = extra
  words[2] = runGrant
  words[3] = modifier
  run('quota', words, 4)
  return words[0]
}

type Breach = BreachStep['breach']
export function nativePool(breach: Breach, limited: Piece | undefined, restored: boolean,
  pile: Piece[], picked: boolean) {
  const { g, site, visited, remaining, individualOrder } = breach
  const r = g.run!, f = r.flags, archives = site.id === 'archives'
  const roots = site.root.length, generation = g.flags['breach:' + site.id]
  const start = 17, length = start + roots + pile.length
  const words = buffer(length)
  words[0] = roots
  words[1] = +archives
  words[2] = remaining
  words[3] = f.noAccess || 0
  words[4] = f.singleAccess || 0
  words[5] = r.accessed
  words[6] = f.skipRoot || 0
  words[7] = f.onlyAccess || 0
  words[8] = limited ? 1 : 0
  words[9] = f.othersAccessed || 0
  words[10] = f.accessPenalty || 0
  words[11] = f.accessLimit || 0
  words[12] = +restored
  words[13] = individualOrder ? 1 : 0
  words[14] = archives && g.manualTiming('runner') ? 1 : 0
  words[15] = g.manualWindows.runner ? 1 : 0
  words[16] = +picked
  for (let i = 0; i < roots + pile.length; i++) {
    const p = i < roots ? site.root[i] : pile[i - roots], uid = p.uid
    words[start + i] =
      (visited.size && visited.has(uid + ':' + p.zone) ? 1 : 0) |
      (g.flags['skipAccess:' + uid] ? 2 : 0) |
      (f['skip:' + uid] ? 4 : 0) |
      (f['excluded:' + uid] === generation ? 8 : 0) |
      (f.onlyAccess && f['only:' + uid] ? 16 : 0) |
      (limited?.uid === uid ? 32 : 0) |
      (i < roots && p.rezzed && def(p).noAccess ? 64 : 0)
  }
  run('candidates', words, length)
  const visible: Piece[] = [], eligible: Piece[] = []
  for (let i = 0; i < roots; i++) if (words[start + i]) visible.push(site.root[i])
  for (let i = 0; i < pile.length; i++) if (words[start + roots + i]) eligible.push(pile[i])
  return { visible, eligible, smart: !!words[0], legacy: !!words[1], keepPicks: !!words[2] }
}

const nextSteps = ['remaining', 'order', 'take'] as const
export function nativeOrder(breach: Breach, visible: Piece[], hidden: Piece[], limited: boolean,
  independent: boolean, keepPicks: boolean) {
  const r = breach.g.run!, f = r.flags
  const words = buffer(12)
  words[0] = visible.length
  words[1] = hidden.length
  words[2] = breach.remaining
  words[3] = f.accessPenalty || 0
  words[4] = r.accessed
  words[5] = breach.start
  words[6] = +limited
  words[7] = f.accessLimit || 0
  words[8] = f.singleAccess || 0
  words[9] = +independent
  words[10] = +keepPicks
  words[11] = visible[0]?.zone === 'discard' && visible[0].faceup ? 1 : 0
  run('order', words, 12)
  if (words[2]) visible.length = hidden.length = 0
  return { accessed: words[0], total: words[1] < 0 ? undefined : words[1], next: nextSteps[words[3]] }
}

export function centralAccess(breach: Breach, hidden: Piece[]) {
  const { g, site } = breach, flags = g.run!.flags
  const hq = site.id === 'hq'
  if (!nativeAccess) {
    if (!hq) return hidden[0]
    if (flags.corpChoosesHQ) return
    return hidden.find(q => flags['chosenHQ:' + q.uid]) ?? hidden[g.random(hidden.length)]
  }
  const length = 2 + hidden.length, words = buffer(length)
  words[0] = +hq
  words[1] = flags.corpChoosesHQ || 0
  if (hq) for (let i = 0; i < hidden.length; i++) words[2 + i] = flags['chosenHQ:' + hidden[i].uid] || 0
  run('select', words, length)
  const slot = words[0]
  if (slot === -2) return // suspend for the Corp's private choice
  return hidden[slot === -1 ? g.random(hidden.length) : slot]
}

export function advance(step: BreachStep, result: string | undefined, observed: boolean) {
  const { breach: { g, start }, index, countOther } = step, r = g.run!
  const changed = r.flags.changedAccess || 0
  if (!nativeAccess) {
    if (observed && (result === 'stolen' || result === 'trashed')) r.flags.changedAccess = changed + 1
    if (countOther && r.accessed >= start + index) r.flags.othersAccessed = 1
    return
  }
  const words = buffer(8)
  words[0] = r.accessed
  words[1] = start
  words[2] = index
  words[3] = +countOther
  words[4] = +(result === 'stolen')
  words[5] = +(result === 'trashed')
  words[6] = +observed
  words[7] = changed
  run('advance', words, 8)
  if (words[0]) r.flags.othersAccessed = 1
  if (words[1]) r.flags.changedAccess = words[1]
}

type Steal = {
  printed: number; surcharge: number; available: number; grip: number; hand: number
  clicks: number; extraClicks: number; printedClicks: number; net: number; damageCost: number
  prevents: boolean; permitted: boolean; before: boolean; label: boolean
}

export function stealTerms(cost: Steal) {
  const { printed, surcharge, available, grip, hand, clicks, extraClicks, printedClicks, net,
    damageCost, prevents, permitted, before, label } = cost
  if (nativeAccess) {
    const words = buffer(14)
    words[0] = printed
    words[1] = surcharge
    words[2] = available
    words[3] = grip
    words[4] = hand
    words[5] = clicks
    words[6] = extraClicks
    words[7] = printedClicks
    words[8] = net
    words[9] = damageCost
    words[10] = +prevents
    words[11] = +permitted
    words[12] = +before
    words[13] = +label
    run('steal', words, 14)
    return { fee: words[0], shortCredits: !!words[1], blocked: !!words[2], additional: !!words[3],
      canSteal: !!words[4], optional: !!words[5] }
  }
  const fee = printed + surcharge, damage = net + damageCost
  const shortClicks = extraClicks > 0 && clicks < extraClicks + printedClicks
  const shortDamage = damage > 0 && (hand < damage + grip || prevents)
  const blocked = shortDamage || shortClicks || !permitted
  return { fee, shortCredits: available < fee, blocked, additional: shortDamage || shortClicks || label,
    canSteal: grip <= hand && available >= fee && !blocked, optional: !!(net || fee || grip || extraClicks || before) }
}

export function trashTerms(discard: boolean, prohibited: boolean, grip: number, hand: number,
  printed: number, modifier: number, credits: number, extra: number) {
  if (nativeAccess) {
    const words = buffer(8)
    words[0] = +discard
    words[1] = +prohibited
    words[2] = grip
    words[3] = hand
    words[4] = printed
    words[5] = modifier
    words[6] = credits
    words[7] = extra
    run('trash', words, 8)
    return { canTrash: !!words[0], cost: words[1], bonus: words[2], available: words[3], affordable: !!words[4] }
  }
  const canTrash = !discard && !prohibited && grip <= hand
  const cost = Math.max(0, printed + modifier), bonus = Math.min(cost, extra), available = credits + bonus
  return { canTrash, cost, bonus, available, affordable: canTrash && available >= cost }
}

export type AccessKind = 'other' | 'basic' | 'tool' | 'required'
const kinds = { other: 0, basic: 1, tool: 2, required: 3 }
export function mandatory<T>(options: T[], actions: AccessKind[], force: boolean, installed: boolean) {
  if (!nativeAccess) {
    const required = actions.includes('required')
    const basic = force && actions.includes('basic')
    if (!required && !basic && (!installed || actions.every(a => a === 'other'))) return options
    return options.filter((_, i) => required ? actions[i] === 'required' : basic ? actions[i] === 'basic' : actions[i] !== 'other')
  }
  const length = 2 + actions.length, words = buffer(length)
  words[0] = +force
  words[1] = +installed
  for (let i = 0; i < actions.length; i++) words[i + 2] = kinds[actions[i]]
  run('mandatory', words, length)
  return words[0] ? options.filter((_, i) => words[i + 2]) : options
}

const methods = { done: 0, steal: 1, trash: 2, tool: 3 }
const outcomes = ['trashed', 'stolen', 'damage', 'agenda', 'trash', 'emit', 'hosted', 'accessed'] as const
export function outcome(method: keyof typeof methods, paid: boolean, netPaid: boolean, net: number,
  faceup: boolean, wasDiscard: boolean, discard: boolean, hosted: boolean) {
  if (!nativeAccess) {
    const next = method === 'done' ? 'trashed' : method === 'steal' ? paid ? 'stolen' : !netPaid && net ? 'damage' : 'agenda'
      : method === 'trash' && !paid ? 'trash' : !wasDiscard && discard ? 'emit' : hosted ? 'hosted' : 'accessed'
    return { next, publish: method === 'trash' && paid && faceup }
  }
  const words = buffer(8)
  words[0] = methods[method]
  words[1] = +paid
  words[2] = +netPaid
  words[3] = net
  words[4] = +faceup
  words[5] = +wasDiscard
  words[6] = +discard
  words[7] = +hosted
  run('outcome', words, 8)
  return { next: outcomes[words[0]], publish: !!words[1] }
}

type Quick = {
  knownBefore: boolean; bypass: boolean; access: boolean; knownAfter: boolean; observesEnd: boolean
  unknownTool: boolean; agenda: boolean
}
type StealPreview = { single: boolean; fee: number; effect: boolean; observed: boolean }
export function archivesSafety(facts: Quick, quote?: StealPreview) {
  const { knownBefore, bypass, access, knownAfter, observesEnd, unknownTool, agenda } = facts
  if (!nativeAccess) {
    const toolSafe = knownBefore && !bypass && !access && knownAfter && !observesEnd && !unknownTool
    const steal = !!(toolSafe && agenda && quote?.single && quote.fee === 0 && !quote.effect && !quote.observed)
    return { toolSafe, safe: toolSafe && (!agenda || steal), steal }
  }
  const words = buffer(11)
  words[0] = +knownBefore
  words[1] = +bypass
  words[2] = +access
  words[3] = +knownAfter
  words[4] = +observesEnd
  words[5] = +unknownTool
  words[6] = +agenda
  words[7] = quote?.single ? 1 : 0
  words[8] = quote?.fee ?? -1
  words[9] = quote?.effect ? 1 : 0
  words[10] = quote?.observed ? 1 : 0
  run('archives', words, 11)
  return { toolSafe: !!words[0], safe: !!words[1], steal: !!words[2] }
}
