import { ruleIndex } from './ruleIndex.ts'
import { plainStop } from './encounterData.ts'
import { catalogKey, joinMessages, labeled, msg } from './messages.ts'
import { registry, type EncounterSub, type Game, type Piece, type Run, type Subroutine } from './api.ts'
import { def } from './pieces.ts'

export { namedSub } from './ruleIndex.ts'

/** CR 9.8.3a orders granted first subroutines by when they began to apply. */
export function stampPrefix(g: Game, source: Piece) {
  if (!g.legacyChoices)
    source.marks.prefixOrder = 1 + Math.max(0, ...g.activeCards('corp').map(p => p.marks.prefixOrder || 0))
}

export function iceSubs(g: Game, ice: Piece, mode?: 'unsuppressed'): Subroutine[] {
  const rule = mode ? registry[ice.id] : def(ice)
  const subs = (!ice.rezzed ? rule.printedSubs : undefined) ?? rule.subs ?? []
  const base = typeof subs === 'function' ? subs(g, ice) : ruleIndex().printedRows(ice.card, subs)
  if (ice.marks.suppressHost && !mode) return base
  const r = g.run
  let before = r?.phase === 'encounter-ice' && displayedIce(r) === ice ? r.beforeSubs : undefined
  const prefixes: { order: number; sub: Subroutine }[] = []
  if (ice.rezzed && g.subtype(ice, 'bioroid')) {
    for (const site of g.servers) for (const p of site.root) {
      const prefix = p.rezzed && def(p).bioroidPrefix
      if (prefix) prefixes.push({ order: p.marks.prefixOrder || 0, sub: prefix })
    }
  }
  let extra = r?.gainedSubs?.[ice.uid]
  if (r?.persistent && r.phase === 'encounter-ice' && displayedIce(r) === ice) {
    for (const source of r.persistent) {
      const sub = def(source).encounterGrantedSub
      if (sub && !source.marks.grantNext && source.uid !== ice.uid) extra = [...(extra ?? []), sub]
    }
  }
  for (const source of g.corp.other) {
    if (source.host !== ice || !def(source).hostedCondition) continue
    const sub = def(source).encounterGrantedSub
    if (sub?.origin === 'before') prefixes.push({ order: source.marks.prefixOrder || 0, sub })
    else if (sub) extra = [...(extra ?? []), sub]
  }
  const copied = r?.gainedSubs?.['before:' + ice.uid]
  if (copied) {
    // A later encounter can grant more copies on top of rows from an
    // earlier encounter. Separate these from any encounter-only prefix.
    const n = r!.ice === ice ? r!.boosts.copiedAfterPrefix || 0 : 0
    before = [...copied.slice(0, n), ...(before ?? []), ...copied.slice(n)]
  }
  if (prefixes.length)
    before = [...(before ?? []), ...prefixes.sort((a,b) => b.order - a.order).map(p => p.sub)]
  const rows = before || extra ? [...(before ?? []), ...base, ...(extra ?? [])] : base
  if (r?.phase === 'encounter-ice' && r.boosts.double && displayedIce(r) === ice)
    return rows.flatMap(row => [row, ...Array<Subroutine>(r.boosts.double).fill(ruleIndex().copies.get(row)!)])
  return rows
}

export class EncounterRow implements EncounterSub {
  instruction: Subroutine
  private status?: 'broken' | 'fired'
  by?: Piece
  settled?: EncounterSub['settled']

  constructor(instruction: Subroutine) { this.instruction = instruction }
  get broken() { return this.status === 'broken' }
  set broken(value: boolean) { this.status = value ? 'broken' : undefined }
  get fired() { return this.status === 'fired' }
  set fired(value: boolean) { this.status = value ? 'fired' : undefined }
  get label() { return this.instruction.label }
  get labelMessage() { return this.instruction.labelMessage }
  get effect() { return this.instruction.effect }
  get origin() { return this.instruction.origin }
  get native() { return this.instruction.native ?? true }
}

// Only exceptions to the printed rule need a snapshot. A settled row
// without an exception ignores later replacements and prohibitions.
export function settleSub(row: EncounterSub, replacement?: Subroutine, noEnd?: number) {
  if (replacement || noEnd) row.settled = { replacement, noEnd: noEnd || undefined }
}

export function liveInstruction(row: EncounterSub, replacement?: Subroutine, noEnd?: number) {
  if (row.broken || row.fired) return { instruction: row.settled?.replacement ?? row, noEnd: row.settled?.noEnd }
  return { instruction: replacement ?? row, noEnd }
}

// Preview and resolution consult the same live sources. Never replace the
// actual subroutine objects. A source may be blanked or leave play before
// a row fires, and a nested encounter can still have a live replacement.
export function replacementSub(g: Game, observe?: (source: Piece) => void) {
  for (const p of g.activeCards()) {
    const rule = def(p).replacementSub
    if (rule?.applies(g, p)) {
      observe?.(p)
      return rule
    }
  }
}

// The rules can still refer to a prior encounter after a swap. Installing
// the original copy again assigns it a fresh uid. Never link the new
// face-down card to the old encounter through that private object identity.
export function displayedIce(r: Run) {
  if (r.replacementIce || (r.phase === 'movement' && r.pastIce && r.pastIce.uid !== r.ice?.uid))
    return undefined
  return r.ice
}

// A settled row retains its instruction, even if a replacement has
// since left play. Use this same list for the board and stat changes.
export function displayedSubs<T>(g: Game, ice: Piece, replacement: Subroutine | undefined,
  visit: (instruction: Subroutine, noEnd?: number, row?: EncounterSub) => T) {
  const r = g.run
  if (!r || displayedIce(r) !== ice || !(r.subs.length || r.phase === 'encounter-ice'))
    return g.subs(ice).map(s => visit(s))
  return r.subs.map(row => {
    const { instruction, noEnd } = liveInstruction(row, replacement, r.flags.noEtr)
    return visit(instruction, noEnd, row)
  })
}

export function describeSub(instruction: Subroutine, noEnd?: number) {
  const { labelMessage = msg(catalogKey(instruction.label)), effect: { subEffect } } = instruction
  if (!noEnd || !subEffect?.end) return { ...labeled(labelMessage), subEffect }
  const { end, ...rest } = subEffect
  const simple = end === 'run' && !Object.keys(rest).length
  const prevented = msg('Can’t end the run this encounter.')
  return { ...labeled(simple ? prevented : joinMessages([labelMessage, prevented])),
    subEffect: subEffect === plainStop ? { safeToFire: true as const } : rest }
}

// CR 9.8.3–4. An ice's variable subroutines disappear last-in first-out.
// Keep the actual objects for the survivors: their status, break source and
// membership in a pending break selection must survive changes of index.
const group = (s: Subroutine) => s.origin ?? (s.native === false ? 'variable' : 'printed')

export function refreshSubs(g: Game) {
  const r = g.run, ice = r?.ice
  if (r?.phase !== 'encounter-ice' || !ice?.rezzed || r.ended || r.flags.bypass || r.flags.redirected) return
  if (!(registry[ice.id].printedSubs || r.gainedSubs?.[ice.uid] || r.gainedSubs?.['before:' + ice.uid] || r.beforeSubs || r.persistent ||
    (g.subtype(ice, 'bioroid') && g.servers.some(site => site.root.some(p => p.rezzed && def(p).bioroidPrefix))) ||
    r.subs.some(s => s.origin === 'globalPrefix'))) return
  const next = g.subs(ice)
  if (next.length === r.subs.length && next.every((s, i) => group(s) === group(r.subs[i]))) return
  const old: Record<ReturnType<typeof group>, Run['subs']> = {
    before: [], variable: [], printed: [], run: [], globalPrefix: [],
  }
  for (const s of r.subs) old[group(s)].push(s)
  r.subs = next.map((s) =>
    old[group(s)].shift() ?? new EncounterRow(s),
  )
}
