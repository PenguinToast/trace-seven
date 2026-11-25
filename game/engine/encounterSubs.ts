import { registry, type Game, type Run, type Subroutine } from './api.ts'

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
