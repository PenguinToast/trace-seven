import { advanceable, assetTriggers, cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, isAgenda, remote, spec } from '../shared.ts'
import { findScoringLine, scoringBlocked, stageAgenda } from './scoring.ts'

// A cheap check may deny an asset even where we'd never stage a
// winning agenda. A counter rules out ordinary campaigns. Require
// another live payoff if it takes an advance to make the ambush work.
export function assetCover(x: Context, trap: Face, advanced: boolean) {
  const c = x.v.corp
  if (advanced && c.hand.some(f => (cardHints[f.id!]?.sellRootPerCounter ?? 0) > 2)) return true
  if (x.m.checked?.includes(trap.uid)) return false
  const pool = remainingDeck(x.v)
  if (!pool) return false
  const ids = [...Object.keys(pool).filter(id => pool[id]), ...c.hand.map(f => f.id!)]
  const bank = c.credits + c.clicks - Number(c.hand.includes(trap)) - (advanced ? 2 : 0)
  return ids.some(id => {
    const f = spec({ uid: '', id }), h = cardHints[id]
    if (f?.type !== 'asset' || id === trap.id || (f.cost ?? 0) > bank) return false
    if (advanceable.has(id) && (assetTriggers.turnStart.includes(id) || h?.directDamage)) return true
    return !advanced && (h?.deferredIncome || h?.economyAction || h?.startIncome || h?.startPayout)
  })
}

// Could the Runner reasonably expect us to leave a real agenda here?
// The registered list is public in Hard skirmish. Subtract public
// copies, but an agenda need not actually be in HQ to be plausible.
export function plausibleDecoy(x: Context, site: Server, trap: Face) {
  if (!x.opponent?.list || x.v.phase !== 'action' || !advanceable.has(trap.id!)) return true
  if (x.m.checked?.includes(trap.uid)) return false
  const pool = remainingDeck(x.v)
  if (!pool) return true
  const c = x.v.corp
  // Swap hidden titles only with R&D. Neither hypothetical card
  // can spend a copy already on the table or in Archives.
  const cards: Face[] = Object.keys(pool).filter(id => pool[id]).map(id => ({ uid: 'decoy/' + id, id }))
  // Reconstruct the pre-install resources if we are deciding whether
  // to pay for another counter. Prior turns are not an extra budget.
  const placed = site.root.includes(trap)
  const spent = placed && trap.installedThisTurn ? counters(trap) : 0
  const hand = c.hand.filter(f => f !== trap), root = site.root.filter(f => f !== trap)
  const options = [...new Map([...cards, ...hand].filter(f => isAgenda(f) && !spec(f).subtypes.includes('public'))
    .map(f => [f.id, f] as const)).values()]
  const hit = cardHints[trap.id!]?.accessDamage
  const shown = placed ? counters(trap) + 1 : Number(!!hit?.perAdvancement && !hit.base)
  const discount = root.reduce((n, t) => n + (t.rezzed && !t.suppressed ? cardHints[t.id!]?.localScoreDiscount ?? 0 : 0), 0)
  const rivals = x.v.servers.filter(t => t !== site && remote(t) && t.root.every(f => spec(f).type === 'upgrade'))
  function stages(ice: Face[]) {
    const room = { ...site, ice, root }
    const servers = x.v.servers.map(s => s === site ? room : s)
    const next = { ...x, roots: x.roots.filter(f => f !== trap),
      server: (id?: string) => id === site.id ? room : x.server(id) }
    return options.some(f => {
      const corp = { ...c, hand: hand.includes(f) ? [...hand, trap] : [...hand, f],
        clicks: c.clicks + Number(placed) + spent, credits: c.credits + spent }
      const probe = { ...next, v: { ...x.v, servers, corp } }
      // Without a visible exception a short agenda stays concealed,
      // while a five-counter score can justify showing two. Accelerators
      // hidden in HQ are optional from the Runner's perspective.
      const need = (f.advancement ?? spec(f).advancement ?? 0) - discount
      const effect = cardHints[f.id!]
      if (!effect?.overadvancePoints && !scoringBlocked(probe, f, true)) {
        // With only public accelerators, would this card already be scored?
        const visible = { ...probe, v: { ...probe.v, corp: { ...corp, hand: [f] } } }
        if (shown >= need || findScoringLine(visible, room, f, true)) return false
        if (shown > Math.max(0, need - 3) && !effect?.advanceCash) return false
      }
      const grade = stageAgenda(probe, room, f).score
      return grade > 0 && !rivals.some(other => stageAgenda(probe, other, f).score > grade)
    })
  }
  if (stages(site.ice)) return true
  // One unexposed layer might be another affordable defense. Avoid
  // enumerating permutations. Reserve the actual trap fee separately.
  const hidden = site.ice.find(f => !f.rezzed && !f.seenId && !x.m.checked?.includes(f.uid))
  if (!hidden) return false
  return cards.filter(f => f.id !== hidden.id && spec(f)?.type === 'ice' &&
    (!counters(hidden) || advanceable.has(f.id!)) && (spec(f).cost ?? 0) <= c.credits + spent)
    .slice(0, 4).some(f => stages(site.ice.map(t => t === hidden ? { ...f, counters: t.counters } : t)))
}
