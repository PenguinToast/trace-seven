import { createHash } from 'node:crypto'
import { stableJSON } from '../stableJSON.ts'
import { priorityPhase } from './timing.ts'
import type { Action, BreakQuote, Side } from '../types.ts'
import { choiceValue, publicDesign, type Decision, type Option, type Run } from './api.ts'

// Changes to this tuple require a recovery version change. Include the
// rule's mode or target for otherwise identical actions. Fail on ambiguity
// instead of guessing from text or position.
export function semanticId(d: Decision, option: Option) {
  return JSON.stringify([
    d.side,
    d.phase,
    d.window,
    d.focus?.uid,
    option.kind,
    option.card,
    option.id,
    option.target,
    option.server,
    option.dynamic,
    option[choiceValue],
  ])
}

// Before pool 5, historicalModes preserves a sole ability's original
// value. When priority and click offers are combined, those two formerly
// unambiguous menus can conflict. Name only the newly ambiguous actions.
export function distinguishCombinedModes(d: Decision) {
  const lone = d.options.filter(o => o.abilityMode && o[choiceValue] === undefined)
  if (!lone.length) return
  // Determine the full group before writing any value. Otherwise the
  // last displayed ability would inherit the old unnamed key.
  const counts = new Map<string, number>()
  for (const o of d.options) {
    const id = semanticId(d, o)
    counts.set(id, (counts.get(id) ?? 0) + 1)
  }
  for (const o of lone) if (counts.get(semanticId(d, o))! > 1) o[choiceValue] = o.abilityMode
}

export function semanticIds(d: Decision): string[] {
  const found = new Set<string>()
  return d.options.map((option) => {
    const id = semanticId(d, option)
    if (found.has(id)) throw new Error('Ambiguous rule choice in ' + d.phase)
    found.add(id)
    return id
  })
}

export function pricedChoice(d: Decision, o: Option) {
  return JSON.stringify([semanticId(d, o), o.creditCost, o.clickCost])
}

// Keep this projection independent of labels, explanations and UI previews.
// Sort only sets of eligible targets, never the player's selected sequence.
const targets = (items?: string[]) => items && [...items].sort()
function breakTerms(q?: BreakQuote) {
  return q && [q.ice, [...q.eligible].sort(), q.native && [...q.native].sort(),
    q.nativeLimit, q.max, q.boost, q.price, q.per, q.clicks, q.exact, q.counterBoost, q.breakCounter, ...(q.fixedBatch ? [true] : [])]
}

export function wireTerms(o: Option | Action) {
  const site = o.serverInstall
  return [
    o.creditCost === null ? 'X' : o.creditCost, o.clickCost, o.trashFromHQ, o.discardCount,
    o.subIndex, o.breakCount, o.counterBoost, o.breakCounter,
    breakTerms(o.breakQuote), o.gripPump, breakTerms(o.gripBreak), o.gripBreak?.cards,
    o.installCost, o.fixedServer, targets(o.replaces), targets(o.runTargets), targets(o.iceHosts),
    o.rigHosts?.map(t => [t.uid, t.cost]).sort(), o.programInstall, targets(o.programTargets),
    site && [site.server, site.zone, site.minimum, targets(site.required), site.cost, site.inwardFrom,
      ...(site.emptyCost === undefined ? [] : [site.emptyCost])],
    // The original one-credit Yes already has a signed key. Preserve it
    // while making a changed price a different offer.
    ...(o.paidSub && o.paidSub.price !== 1 ? [o.paidSub.price] : []),
  ]
}

// A queued answer is matched against a later offer, including payment
// constraints beyond credits and clicks. Older choices have their own tuple.
export function queuedChoice(d: Decision, o: Option, legacy: boolean) {
  if (legacy) return pricedChoice(d, o)
  const terms = wireTerms(o).slice(2)
  if (!terms.some(value => value !== undefined)) return pricedChoice(d, o)
  const digest = createHash('sha256').update(stableJSON(terms)).digest('base64url')
  return JSON.stringify([semanticId(d, o), o.creditCost, o.clickCost, digest])
}

// A print picker without a physical copy chooses a public design. Picks
// of hidden copies also show titles, but their rule value is the copy UID.
export function namedDesign(o: Option) {
  return o[publicDesign]
}

export function priorityOptions(d: Decision) {
  return d.earlyChoice ? d.options.filter(o => !o.earlyAnswer) : d.options
}

// Recheck the entire paid menu and any run destination. Button order
// and localized labels can change without invalidating a private choice.
export function offerKey(r: Run | undefined, d: Decision, legacy: boolean) {
  // A pass quoted before approach covers paid options only. It never
  // answers a trigger, even when both are shown in one decision.
  if (d.earlyChoice) d = { side: d.side, phase: priorityPhase(d.window!), window: d.window,
    options: priorityOptions(d) }
  const menu = d.options.filter(o => o.kind !== 'continue' && !o.secondary).map(o =>
    queuedChoice(d, o, legacy)).sort()
  return createHash('sha256').update(JSON.stringify([
    d.side, d.phase, d.window, r?.server, r?.position, r?.ice?.uid, r?.ice?.rezzed, menu,
  ])).digest('base64url')
}

// Some rules offered a public mode before the live Action had a mode field.
// Decode only these closed-domain choices. The rest of the tuple can include
// unseen card copies, payment accounts, trigger targets or nested answers.
const publicModes = new Set([
  'action', 'advance', 'archives', 'bottom', 'click', 'connection', 'credits', 'damage', 'deck',
  'decline', 'discard', 'draw', 'draw-1', 'draw-2', 'draw-gain', 'end', 'event', 'gain', 'gain-click',
  'gain-draw', 'grip', 'hand', 'hardware', 'hq', 'lose-click', 'net', 'none', 'pay', 'program',
  'publicity', 'rd', 'remove', 'remove-tag', 'remove-tags', 'remove-virus', 'resolve', 'resource',
  'score', 'shuffle', 'skip', 'spend', 'stack', 'tag', 'tags', 'take', 'take-tag', 'top', 'trash', 'unmatched',
  'untag', 'virtual',
])

export function publicMode(value: unknown): string | undefined {
  if (typeof value === 'string' && publicModes.has(value)) return value
}

// Historical records may have only the old recovery tuple.
export function publicChoice(identity: string, actor: Side): string | undefined {
  if (typeof identity !== 'string' || identity.length > 2048 || !identity.startsWith('[')) return
  let fields: unknown
  try { fields = JSON.parse(identity) } catch { return }
  if (!Array.isArray(fields) || fields.length !== 11 || fields[0] !== actor || fields[4] !== 'choice') return
  return publicMode(fields[10])
}
