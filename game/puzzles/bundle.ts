import { archivesSelection, serverReplacements, targetProblem, validatePicks, validateProgramReview } from '../engine/selection.ts'
import { validateDiscards } from '../engine/turnDiscard.ts'
import { canBreak } from '../engine/breakPlan.ts'
import { gripBreakProblem } from '../gripBreak.ts'
import { programInstallTotals } from '../programInstall.ts'
import { stableJSON } from '../stableJSON.ts'
import type { Action, ArchivesPlan, Face, MovePlan, View } from '../types.ts'
import { positionCopies } from './locations.ts'
import type { PuzzleBundle, PuzzleCopy } from './types.ts'

// Offline audit. Rust has resolved the complete ordered group on the
// authored position. Bind just those buttons to the current board controls.
export function bundlePlan(view: View, first: Action, bundle: PuzzleBundle, selected: Action[]): MovePlan | undefined {
  if (Object.keys(bundle).length !== 1) return
  if ('orderKeys' in bundle || 'pickKeys' in bundle) {
    const count = ('orderKeys' in bundle ? bundle.orderKeys : bundle.pickKeys).length
    if (selected.length !== count || selected[0] !== first || new Set(selected).size !== count) return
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
    if (view.side !== 'runner' || !view.archivesQuote) return
    const picks: ArchivesPlan = []
    const sources = new Map<string, number>()
    for (const row of bundle.archives) {
      const target = resolve(row.target), source = row.source && resolve(row.source)
      if (!target || !/^archives\.\d+$/.test(row.target.slot)) return
      const actions = view.actions.filter(a => a.archives && a.card === target)
      if (actions.length !== 1) return
      const { archives, key } = actions[0]
      if (!archives || picks.some(p => p.key === key) || archives.safe !== row.safe || archives.steal !== row.steal) return
      // Bind tools by their visible copies, independent of the order in
      // which this board presents them. The engine validates funding.
      const tools = new Map(archives.tools.map(tool => [tool.uid, tool]))
      if (tools.size !== archives.tools.length) return
      for (const { slot, ...terms } of row.tools) {
        const uid = resolve({ slot, id: terms.id })
        if (!uid) return
        const tool = tools.get(uid)
        if (!tool) return
        // Earlier puzzles named a tool once. Compare their original terms
        // without granting the new allowance to the authored selection.
        const { remaining: _remaining, ...original } = tool
        if (stableJSON(terms.remaining === undefined ? original : tool) !== stableJSON({ ...terms, uid })) return
        tools.delete(uid)
      }
      if (tools.size) return
      if (row.source) {
        const tool = row.tools.find(t => t.slot === row.source?.slot)
        if (!source || !tool) return
        const remaining = sources.get(source) ?? tool.remaining ?? 1
        if (remaining < 1 || (sources.has(source) && tool.remaining === undefined)) return
        sources.set(source, remaining - 1)
      }
      picks.push({ key, ...(source && { source }) })
    }
    if (picks[0]?.key === first.key) return { archives: { quote: view.archivesQuote, picks } }
    return
  }
  if ('runServer' in bundle || 'iceHost' in bundle || 'rigHost' in bundle) {
    let plan: MovePlan
    if ('runServer' in bundle) plan = { runServer: bundle.runServer }
    else {
      const host = resolve('iceHost' in bundle ? bundle.iceHost : bundle.rigHost)
      if (!host) return
      plan = 'iceHost' in bundle ? { iceHost: host } : { rigHost: host }
    }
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
