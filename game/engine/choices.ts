import { createHash } from 'node:crypto'
import { priorityPhase } from './timing.ts'
import type { Side } from '../types.ts'
import { choiceValue, type Decision, type Option, type Run } from './api.ts'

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

export function priorityOptions(d: Decision) {
  return d.earlyChoice ? d.options.filter(o => o.kind !== 'choice') : d.options
}

// Recheck the entire paid menu and any run destination. Button order
// and localized labels can change without invalidating a private choice.
export function offerKey(r: Run | undefined, d: Decision) {
  // A pass quoted before approach covers paid options only. It never
  // answers a trigger, even when both are shown in one decision.
  if (d.earlyChoice) d = { side: d.side, phase: priorityPhase(d.window!), window: d.window,
    options: priorityOptions(d) }
  const menu = d.options.filter(o => o.kind !== 'continue' && !o.secondary).map(o =>
    pricedChoice(d, o)).sort()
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
