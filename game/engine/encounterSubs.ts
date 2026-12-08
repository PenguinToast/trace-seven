import { ruleIndex } from './ruleIndex.ts'
import { joinMessages, labeled, msg } from './messages.ts'
import { registry, type EncounterSub, type Game, type Piece, type Run, type Subroutine } from './api.ts'
import { def } from './pieces.ts'

export { namedSub } from './ruleIndex.ts'

export function iceSubs(g: Game, ice: Piece): Subroutine[] {
  const rule = def(ice)
  const subs = (!ice.rezzed ? rule.printedSubs : undefined) ?? rule.subs ?? []
  return typeof subs === 'function' ? subs(g, ice) : ruleIndex().printedRows(ice.card, subs)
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
export function replacementSub(g: Game) {
  for (const p of g.activeCards()) {
    const rule = def(p).replacementSub
    if (rule?.applies(g, p)) return rule
  }
}

export function describeSub(instruction: Subroutine, noEnd?: number) {
  const { label, effect: { subEffect } } = instruction
  if (!noEnd || !subEffect?.end) return { ...labeled(msg(label)), subEffect }
  const { end, ...rest } = subEffect
  const simple = end === 'run' && !Object.keys(rest).length
  const prevented = msg('Can’t end the run this encounter.')
  return { ...labeled(simple ? prevented : joinMessages([msg(label), prevented])), subEffect: rest }
}

// CR 9.8.3–4. An ice's variable subroutines disappear last-in first-out.
// Keep the actual objects for the survivors: their status, break source and
// membership in a pending break selection must survive changes of index.
const group = (s: Subroutine) => s.origin ?? (s.native === false ? 'variable' : 'printed')

export function refreshSubs(g: Game) {
  const r = g.run, ice = r?.ice
  if (r?.phase !== 'encounter-ice' || !ice?.rezzed || r.ended || r.flags.bypass || r.flags.redirected) return
  if (!(registry[ice.id].printedSubs || r.gainedSubs?.[ice.uid] || r.beforeSubs)) return
  const next = g.subs(ice)
  if (next.length === r.subs.length && next.every((s, i) => group(s) === group(r.subs[i]))) return
  const old: Record<ReturnType<typeof group>, Run['subs']> = {
    before: [], variable: [], printed: [], run: [],
  }
  for (const s of r.subs) old[group(s)].push(s)
  r.subs = next.map((s) =>
    old[group(s)].shift() ?? new EncounterRow(s),
  )
}
