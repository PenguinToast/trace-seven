// A plan can be checked against a seat's offer before any rules execute.
// These checks also work on the signed menus in authored puzzles.
import type { BoardPlan } from '../protocol.ts'
import type { Action } from '../types.ts'
import type { Decision, Option } from './api.ts'
import { InvalidInstall, InvalidPick } from './errors.ts'

// Check the offer before playing the first move. A puzzle can reach
// the same decision with different targets or a different strength cost.
export function targetProblem(play: Action | undefined, { runServer, iceHost, rigHost }: BoardPlan) {
  if (!play?.card) return 'Choose a card to play.'
  if (runServer) return play.runTargets?.includes(runServer) ? undefined : 'That card cannot run this server.'
  if (rigHost) return play.rigHosts?.some(h => h.uid === rigHost) ? undefined : 'That card cannot be hosted here.'
  if (!iceHost || !play.iceHosts?.includes(iceHost)) return 'That card cannot be hosted on this ice.'
}

export function serverReplacements<T extends { uid: string }>(
  quote: NonNullable<Option['serverInstall']>, cards: T[], uids: string[],
) {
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

export function validateProgramReview(a: Pick<Option, 'programInstall' | 'card' | 'programTargets'>, review: true | string) {
  if (!a.programInstall || review !== true && (!a.card || !a.programTargets?.includes(review)))
    throw new InvalidInstall('Invalid install plan')
}

export function validatePicks<T extends Pick<Option, 'card' | 'id' | 'kind' | 'triggerIncome' | 'cardPick'>>(
  d: Pick<Decision, 'phase' | 'pickGroup' | 'pickProgress'> & { options: Pick<Option, 'mode'>[] },
  selected: T[], identity: (a: T) => string | number | undefined, incomeOrder: boolean,
) {
  const group = d.pickGroup, progress = d.pickProgress
  if (incomeOrder) {
    const invalid = !selected.length || selected.some(a => !a.triggerIncome || !a.card) || new Set(selected.map(a => a.card)).size !== selected.length
    if (invalid) throw new InvalidPick('Choose distinct income sources')
    return false
  }
  if (d.phase !== 'choice' || !group || !progress) throw new InvalidPick('Choose cards one at a time here')
  const left = progress.limit - (progress.orderedPrints ?? progress.picked).length
  const partial = selected.length < left
  // A nonempty pile can be submitted before the server has offered
  // Decline. That option becomes available after the minimum is met.
  const canFinish = group.minimum !== undefined
    ? selected.length + progress.picked.length >= group.minimum
    : d.options.some(a => a.mode === 'decline')
  if (!selected.length || selected.length > left ||
      partial && !canFinish ||
      selected.some(a => !(a.kind === 'select' || a.cardPick) || !identity(a)) ||
      new Set(selected.map(a => group.distinct ? a.id : identity(a))).size !== selected.length)
    throw new InvalidPick('Choose distinct eligible cards within the limit')

  return partial
}

// A bundle contains only keys from this order menu. Sources come first,
// followed by the optional subset of public copies the decline applies to.
// A root, a hidden discard, or a repeated key is never a valid scope.
export function archivesSelection(
  options: Pick<Option, 'mode' | 'accessSource' | 'card' | 'id' | 'pickPurpose'>[],
  faceup: ReadonlySet<string>,
) {
  const tools = new Set<string>(), copies = new Set<string>()
  for (const a of options) {
    if (a.mode === 'skip-faceup' && a.accessSource && !copies.size && !tools.has(a.accessSource))
      tools.add(a.accessSource)
    else if (tools.size && a.pickPurpose === 'access' && a.id && a.card && faceup.has(a.card) && !copies.has(a.card))
      copies.add(a.card)
    else throw new InvalidPick('Invalid Archives selection')
  }
  if (!tools.size) throw new InvalidPick('Choose an Archives ability')
  return { tools, copies }
}
