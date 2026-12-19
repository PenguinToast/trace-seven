import { serverReplacements, validateProgramReview } from '../engine/installPlan.ts'
import { validateDiscards } from '../engine/turnDiscard.ts'
import { validatePicks } from '../engine/groupPick.ts'
import { archivesSelection } from '../engine/declineRest.ts'
import { canBreak } from '../engine/breakPlan.ts'
import { targetProblem } from '../boardMoves.ts'
import { gripBreakProblem } from '../gripBreak.ts'
import type { BoardPlan } from '../protocol.ts'
import { programInstallTotals } from '../programInstall.ts'
import { stableJSON } from '../stableJSON.ts'
import type { Action, ArchivesPlan, Face, View } from '../types.ts'
import { puzzleArchives } from './recording.ts'
import { positionCopies } from './locations.ts'
import type { PuzzleBundle, PuzzleCopy, PuzzleMove } from './types.ts'

// An opponent can encounter the same decision after a different opening.
// Match the selection against today's offer before committing to that path.
export function bundlePlan(view: View, first: Action, bundle: PuzzleBundle,
  options: { action: Action; move: PuzzleMove }[]): BoardPlan | undefined {
  if ('orderKeys' in bundle || 'pickKeys' in bundle) {
    const index = new Map(options.map(o => [stableJSON(o.move), o.action]))
    const selected = ('orderKeys' in bundle ? bundle.orderKeys : bundle.pickKeys).map(m => index.get(stableJSON(m)))
    if (!selected.every(a => a !== undefined) || selected[0] !== first || new Set(selected).size !== selected.length) return
    const keys = selected.map(a => a.key)
    if ('orderKeys' in bundle)
      return selected.length === view.reaction?.order?.cards.length && selected.every(a => a.trigger)
        ? { orderKeys: keys } : undefined
    if (first.mode === 'skip-faceup')
      archivesSelection(selected, new Set(view.corp.discard.filter(c => c.id).map(c => c.uid)))
    else validatePicks({ ...view, options: view.actions }, selected, a => a.card ?? a.key, !!view.reaction?.order)
    return { pickKeys: keys }
  }
  const copies = positionCopies<Face>(view, c => c.hosted)
  function resolve({ slot, id }: Pick<PuzzleCopy, 'slot'> & { id?: string }) {
    const card = copies.get(slot)
    return card && card.id === id ? card.uid : undefined
  }
  if ('archives' in bundle) {
    const archives: ArchivesPlan = []
    const actions = new Map(view.actions.filter(a => a.archives).map(a => [a.card, a]))
    for (const row of bundle.archives) {
      const target = resolve(row.target), source = row.source && resolve(row.source)
      const pick = target && actions.get(target)
      if (!pick || row.source && !source) return
      archives.push({ key: pick.key, ...(source && { source }) })
    }
    if (archives[0]?.key !== first.key) return
    const quoted = puzzleArchives(view, archives)
    if (view.archivesQuote && quoted && stableJSON(quoted) === stableJSON(bundle.archives))
      return { archives: { quote: view.archivesQuote, picks: archives } }
    return
  }
  if ('runServer' in bundle || 'iceHost' in bundle || 'rigHost' in bundle) {
    const plan = 'runServer' in bundle ? { runServer: bundle.runServer } :
      'iceHost' in bundle ? { iceHost: resolve(bundle.iceHost) } : { rigHost: resolve(bundle.rigHost) }
    if (view.side === 'runner' && !targetProblem(first, plan)) return plan
    return
  }
  if ('gripBreak' in bundle) {
    const b = bundle.gripBreak
    const ice = b.ice && resolve(b.ice), cards = b.cards.map(resolve)
    if (view.side !== 'runner' || b.ice && !ice || !cards.every(c => c !== undefined)) return
    const gripBreak = { ...(ice && { ice }), cards, subs: b.subs }
    if (!gripBreakProblem(view, first, gripBreak)) return { gripBreak }
    return
  }
  if ('reviewPrograms' in bundle) {
    const reviewPrograms = bundle.reviewPrograms === true ? true : resolve(bundle.reviewPrograms)
    if (view.side !== 'runner' || !reviewPrograms) return
    validateProgramReview(first, reviewPrograms)
    return { reviewPrograms }
  }
  if ('breakPlan' in bundle) {
    const ice = resolve(bundle.breakPlan.ice), { subs } = bundle.breakPlan
    if (ice && first.paidSub?.ice === ice && subs.length === 1 && first.paidSub.eligible.includes(subs[0]))
      return { breakPlan: { ice, subs } }
    if (ice && first.breakQuote?.ice === ice && canBreak(first.breakQuote, subs) &&
        subs.every((n, i) => !i || n > subs[i - 1])) return { breakPlan: { ice, subs } }
    return
  }
  const ids = ('discards' in bundle ? bundle.discards : bundle.trashInstalled).map(resolve)
  if (!ids.every(uid => uid !== undefined) || new Set(ids).size !== ids.length) return
  if ('discards' in bundle) {
    validateDiscards({ options: view.actions }, first, view[view.side].hand, ids)
    return { discards: ids }
  }
  if (view.side === 'runner') {
    if (!view.programInstall || (ids.length ? first.card !== ids[0] : first.mode !== 'decline') ||
        ids.some(uid => !view.actions.some(a => a.card === uid)) ||
        !programInstallTotals(view.programInstall, ids).valid) return
  } else {
    const quote = first.serverInstall
    if (!quote) return
    const eligible = view.servers.find(s => s.id === quote.server)?.[quote.zone]
    if (!eligible) return
    serverReplacements(quote, eligible, ids)
  }
  return { trashInstalled: ids }
}
