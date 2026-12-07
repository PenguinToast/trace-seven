import { joinMessages, labeled, msg } from './messages.ts'
import { registry, type Game, type Run, type Subroutine } from './api.ts'
import { def } from './pieces.ts'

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
    old[group(s)].shift() ?? { ...s, native: s.native ?? true, fired: false, broken: false },
  )
}
