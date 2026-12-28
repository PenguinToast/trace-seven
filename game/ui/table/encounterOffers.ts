import { cards } from '../../catalog.ts'
import { joinMessages, msg } from '../../engine/messages.ts'
import type { Action, Face, UnavailableAction, View } from '../../types.ts'
import { buttonTerms } from './buttonTerms.ts'
import { cardLocations } from './choiceLabels.ts'

export type BlockedBreak = { face: Face; blocked: UnavailableAction }

// Signed action keys change at every decision. Keep the physical copy
// and mode mounted while always dispatching the newly supplied command.
type EncounterEntry = { face: Face } & ({ a: Action } | { blocked: UnavailableAction })
const interfaceMode = (a: Action) => a.breakMode ?? (a.breakCount ? a.abilityMode : undefined)
export function arrangeEncounter<T extends EncounterEntry>(rig: Face[], entries: T[]) {
  const order = new Map(rig.map((f, i) => [f.uid, i]))
  const counts = new Map<string, number>()
  return entries.map(entry => {
    const mode = 'a' in entry ? entry.a : entry.blocked
    const breaking = 'a' in entry
      ? 'fullKey' in entry || !!entry.a.breakCount || !!entry.a.encounterBreak
      : !!entry.blocked.encounterBreak
    const group = breaking ? 0 : 1
    const uid = entry.face.uid
    if (!order.has(uid)) order.set(uid, order.size)
    const name = breaking && 'a' in entry ? interfaceMode(entry.a) : mode.abilityMode
    const slot = JSON.stringify([uid, group, name ?? mode.abilityOrder])
    const nth = counts.get(slot) ?? 0
    counts.set(slot, nth + 1)
    return { entry, group, key: slot + nth, index: order.get(uid)!, mode: mode.abilityOrder ?? 0 }
  }).sort((a, b) => a.group - b.group || a.index - b.index || a.mode - b.mode)
}

// A direct printed activation stays available even if it cannot clear
// the whole ice. Exact-count menus use the numbered picker instead of
// listing every quantity. Never duplicate the same full-break route.
export function manualEncounterOffer(v: View, a: Action) {
  return v.window === 'encounter-ice' && !!(a.breakCount || a.encounterBreak) &&
    !!a.terms && !a.playWarning && !a.fullBreakActivation && !a.breakQuote?.exact
}

// Only the engine knows which interfaces match this ice. Keep its
// unavailable offers separate from commands, including in older views
// without this metadata. A legal plan may include an initial boost.
export function blockedEncounterOffers(v: View, ice: Face): BlockedBreak[] {
  if (!v.unavailable || !ice.subs?.some(s => !s.broken && !s.fired)) return []
  const plans = new Set(v.actions.filter(a => a.breakQuote || a.gripBreak ||
    a.dynamic === 'auto-pump-and-break').map(a => JSON.stringify([a.card, interfaceMode(a)])))
  let places: ReturnType<typeof cardLocations> | undefined
  const result: BlockedBreak[] = []
  for (const [uid, modes] of Object.entries(v.unavailable)) {
    for (const blocked of modes) {
      if (blocked.encounterAbility !== ice.uid &&
          (blocked.encounterBreak !== ice.uid || plans.has(JSON.stringify([uid, blocked.abilityMode])))) continue
      const face = v.rig.find(f => f.uid === uid) ?? (places ??= cardLocations(v)).get(uid)?.face
      if (face?.id) result.push({ face, blocked })
    }
  }
  return result
}

// Hosted cards, identities and ice can offer the same kinds of activations
// as cards on the mat. Merge by action identity, never by title or price.
export function encounterOffers(panel: Action[], quick: Action[], fullGrip: (a: Action) => boolean,
  inspecting: boolean, live: number) {
  const all = [...new Set([...quick, ...panel])]
  const full = all.filter(a => a.dynamic === 'auto-pump-and-break' || (!inspecting && fullGrip(a)))
  const covered = new Set(full.map(a => a.card))
  const other = all.filter(a => !full.includes(a) &&
    !(a.fullBreakActivation && covered.has(a.card) && (live === 1 || (!inspecting && a.breakQuote))))
  return { full, other }
}

// On the final row, two different activations can cost the same and
// break the same number of rows. Keep the printed effect distinct from
// the selected count used for pricing and submitting the command.
export function distinctBreakEffect(a: Action, alternatives: readonly Action[], selected: number) {
  if (!a.card || !alternatives.some(b => b.card === a.card && b.key !== a.key && b.breakQuote)) return
  if (!selected) return a.dynamic === 'auto-pump-and-break' ? msg('Break all') : undefined
  if (!a.breakQuote || !a.terms) return
  // Ice subtype can be the sole difference between two interfaces.
  const { effect, detail } = buttonTerms(a.terms)
  return joinMessages([effect, msg('{0} selected', selected), ...(detail ? [detail] : [])])
}

// A confirmation and a numbered menu can both prevent damage. Keep
// the original actions, and leave incomplete or mixed menus intact.
export function preventionMenu(actions: Action[], incoming?: View['incomingDamage']) {
  const declines = actions.filter(a => a.answer === false || a.pickPurpose === 'preventDamage' && a.mode === 0)
  if (declines.length !== 1 || actions.length < 2) return
  const skip = declines[0]
  if (skip.kind !== 'choice' || skip.terms) return
  const offers = []
  let hit = incoming
  for (const a of actions) {
    if (a === skip) continue
    const terms = a.terms
    if (!terms || a.kind !== 'choice') return
    const quote = terms.prevention
    // Older numbered offers have a price and use the amount as their mode.
    const amount = quote?.amount ?? (a.pickPurpose === 'preventDamage' ? a.mode : undefined)
    if (typeof amount !== 'number' || !Number.isSafeInteger(amount) || amount < 1) return
    if (skip.answer === false ? !a.answer || actions.length !== 2
      : a.pickPurpose !== 'preventDamage' || amount !== a.mode) return
    if (!!terms.cost === !!quote?.gain) return
    if (quote?.avoids) {
      if (incoming || actions.length !== 2) return
      hit = { amount, type: quote.avoids, prevented: 0 }
    }
    if (!hit || amount > hit.amount) return
    offers.push({ action: a, terms, left: hit.amount - amount })
  }
  if (hit) return { skip, offers, hit }
}

// Grip size is public. Only the Runner can forecast from card costs. The firing instruction
// supplies the condition, and the printed cost is independent of discounts.
export function damageRisk(v: View, remaining: number, oddEnds: boolean) {
  if (!remaining) return
  const grip = v.runner.hand
  if (remaining > grip.length) return 'flatline'
  if (v.side !== 'runner' || !oddEnds || !v.run || grip.some(c => !c.id)) return
  const odd = grip.filter(c => (cards[c.id!].cost ?? 0) % 2).length
  if (odd) return odd === grip.length ? 'end' : 'possible'
}
