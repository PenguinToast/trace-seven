import type { BreachStep } from './access.ts'
import type { Piece } from './api.ts'

export function quota(grant: number, extra: number, runGrant: number, modifier: number) {
  return 1 + grant + extra + runGrant + modifier
}

type Breach = BreachStep['breach']
export function centralAccess(breach: Breach, hidden: Piece[]) {
  const { g, site } = breach, flags = g.run!.flags
  const hq = site.id === 'hq'
  if (!hq) return hidden[0]
  if (flags.corpChoosesHQ) return
  return hidden.find(q => flags['chosenHQ:' + q.uid]) ?? hidden[g.random(hidden.length)]
}

export function advance(step: BreachStep, result: string | undefined, observed: boolean) {
  const { breach: { g, start }, index, countOther } = step, r = g.run!
  const changed = r.flags.changedAccess || 0
  if (observed && (result === 'stolen' || result === 'trashed')) r.flags.changedAccess = changed + 1
  if (countOther && r.accessed >= start + index) r.flags.othersAccessed = 1
  return
}

type Steal = {
  printed: number; surcharge: number; available: number; grip: number; hand: number
  clicks: number; extraClicks: number; printedClicks: number; net: number; damageCost: number
  prevents: boolean; permitted: boolean; before: boolean; label: boolean
}

export function stealTerms(cost: Steal) {
  const { printed, surcharge, available, grip, hand, clicks, extraClicks, printedClicks, net,
    damageCost, prevents, permitted, before, label } = cost
  const fee = printed + surcharge, damage = net + damageCost
  const shortClicks = extraClicks > 0 && clicks < extraClicks + printedClicks
  const shortDamage = damage > 0 && (hand < damage + grip || prevents)
  const blocked = shortDamage || shortClicks || !permitted
  return { fee, shortCredits: available < fee, blocked, additional: shortDamage || shortClicks || label,
    canSteal: grip <= hand && available >= fee && !blocked, optional: !!(net || fee || grip || extraClicks || before) }
}

export function trashTerms(discard: boolean, prohibited: boolean, grip: number, hand: number,
  printed: number, modifier: number, credits: number, extra: number) {
  const canTrash = !discard && !prohibited && grip <= hand
  const cost = Math.max(0, printed + modifier), bonus = Math.min(cost, extra), available = credits + bonus
  return { canTrash, cost, bonus, available, affordable: canTrash && available >= cost }
}

export type AccessKind = 'other' | 'basic' | 'tool' | 'required'
export function mandatory<T>(options: T[], actions: AccessKind[], force: boolean, installed: boolean) {
  const required = actions.includes('required')
  const basic = force && actions.includes('basic')
  if (!required && !basic && (!installed || actions.every(a => a === 'other'))) return options
  return options.filter((_, i) => required ? actions[i] === 'required' : basic ? actions[i] === 'basic' : actions[i] !== 'other')
}

export function outcome(method: 'done' | 'steal' | 'trash' | 'tool', paid: boolean, netPaid: boolean, net: number,
  faceup: boolean, wasDiscard: boolean, discard: boolean, hosted: boolean) {
  const next = method === 'done' ? 'trashed' : method === 'steal' ? paid ? 'stolen' : !netPaid && net ? 'damage' : 'agenda'
    : method === 'trash' && !paid ? 'trash' : !wasDiscard && discard ? 'emit' : hosted ? 'hosted' : 'accessed'
  return { next, publish: method === 'trash' && paid && faceup }
}

type Quick = {
  knownBefore: boolean; bypass: boolean; access: boolean; knownAfter: boolean; observesEnd: boolean
  unknownTool: boolean; agenda: boolean
}
type StealPreview = { single: boolean; fee: number; effect: boolean; observed: boolean }
export function archivesSafety(facts: Quick, quote?: StealPreview) {
  const { knownBefore, bypass, access, knownAfter, observesEnd, unknownTool, agenda } = facts
  const toolSafe = knownBefore && !bypass && !access && knownAfter && !observesEnd && !unknownTool
  const steal = !!(toolSafe && agenda && quote?.single && quote.fee === 0 && !quote.effect && !quote.observed)
  return { toolSafe, safe: toolSafe && (!agenda || steal), steal }
}
