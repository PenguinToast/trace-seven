import type { Context } from '../context.ts'
import { traceBoostNeeded } from '../trace.ts'
import { cardHints } from '../../registry.ts'
import { contestBank, extraRunnerClicks, publicRunCredits } from '../runEconomy.ts'
import { counters, has, isAgenda, left, plan, remote, skip, spec, type Plan } from '../shared.ts'
import type { Face, Action, Server } from '../../types.ts'
import { scoringDefense } from './defense.ts'
import { defaultServer, findScoringLine, lethalScore } from './scoring.ts'
import { startIncome } from './turnAssets.ts'

const rp = 'jinteki_replicating_perfection'
const caprice = 'caprice_nisei', ash = 'ash_2x3zb9cy'
const guard = (f: Face) => !f.suppressed && (f.id === caprice || f.id === ash)
const nisei = (x: Context) => x.v.corp.scored.reduce((n, f) =>
  n + (f.id === 'nisei_mk_ii' && !f.suppressed ? counters(f, 'agenda') : 0), 0)
const fund = 'Ice only protects your agenda if you can pay its rez cost.'
const defend = 'Protect a remote before installing an agenda. Keep credits available to rez this ice.'
const finish = 'Keep the remote funded and finish this agenda on your next turn.'
const cache = new WeakMap<Context, Map<Action, Plan>>()

// The first central run need only begin. Don't assume that the Runner
// pays through its ice. A scored Nisei spent after passing the remote's
// ice forces another trip, as can Caprice or a successful Ash trace.
function protection(x: Context, s: Server, budget: number, steal: number, perfection: boolean) {
  const { v } = x, r = v.runner
  const clicks = 4 + extraRunnerClicks(v.rig) - Number(perfection) -
    Number(v.corp.other.some(f => f.id === 'enhanced_login_protocol' && !f.suppressed && f.otherZone !== 'removed'))
  const attempts = 1 + nisei(x)
  const wall = scoringDefense(x, s, budget)
  const spare = clicks - attempts
  const bank = contestBank(v, spare) + publicRunCredits(v, s)
  const required = wall.clickBreak?.required ? wall.clickBreak.clicks : 0
  // Missing breakers can appear before a run. A second layer or a
  // funded upgrade still improves such a server.
  const blocked = wall.stop || spare < attempts * required || wall.toll * attempts + steal > bank
  let value = blocked ? 7 : Math.min(5, wall.tax) + Math.min(2, steal / 2)
  let cash = budget - wall.paid
  for (const id of [caprice, ash]) {
    const f = s.root.find(t => guard(t) && t.id === id)
    if (!f || x.roots.some(t => t !== f && t.rezzed && t.id === id)) continue
    const fee = f.rezzed ? 0 : spec(f).cost ?? 0
    if (cash < fee) continue
    cash -= fee
    if (id === caprice) {
      // A contested bid is never a certain stop. Count the upgrade
      // only when we can afford to vary the bid.
      if (cash > 0) value += 2 + Number(cash > 1)
      cash -= Math.min(2, cash)
    } else if (cash >= traceBoostNeeded(v, 4) + bank - r.credits - wall.toll - steal) value += 3
  }
  return value + Math.min(2, attempts - 1)
}

function schedule(x: Context, perfection: boolean) {
  const { v } = x, c = v.corp
  const menu = new Map<Action, Plan>()
  const agendas = c.hand.filter(t => isAgenda(t) && left(t) >= 4 && left(t) <= 5)
  const installed = x.roots.find(isAgenda)
  const rooms = v.servers.filter(s => remote(s) && s.ice.length)
  const income = startIncome(x)
  // The ordinary policy can force a race near exhaustion or look for
  // a fast score. Never require ice from a list that contains none.
  const waitForProtection = perfection && c.deck > 5 && x.m.corpStyle?.ice !== 0 && !x.m.corpStyle?.fast
  for (const a of v.actions) {
    if (a.secondary) continue
    const f = x.face(a.card), site = x.server(a.server) ?? defaultServer
    if (perfection && a.kind === 'play' && f && spec(f).type === 'ice' && !site.ice.length &&
        (site.id === 'rd' || site.id === 'hq' && c.hand.some(isAgenda))) {
      const wall = scoringDefense(x, { ...site, ice: [f] }, c.credits + c.clicks - 1)
      if (wall.tax >= 1 || wall.stop) {
        const weight = Number(wall.stop) + Math.min(5, wall.tax) * 0.3 - wall.paid * 0.25
        menu.set(a, plan(18 + weight + Number(site.id === 'rd'),
          site.id === 'rd' ? 'Force the Runner to deal with ice before seeing your next draw.' :
            'Protect agendas in HQ from repeated random accesses.'))
      }
      continue
    }
    if (installed) {
      if (a.kind === 'advance' && f && installed === f && left(f) > 0) {
        if (left(f) <= Math.min(c.clicks, c.credits) || left(f) > 3)
          menu.set(a, plan(24, 'Each basic advance costs one click and one credit. Meet the requirement, then score.'))
      }
      continue
    }
    if (!f || a.kind !== 'play') continue
    const { type } = spec(f)
    if (type === 'agenda' && agendas.includes(f) && remote(site) &&
        (perfection || site.root.some(guard) || nisei(x))) {
      const needed = left(f)
      const replacement = site.root.find(t => spec(t).type === 'asset')
      if (replacement && !['sundew', 'mental_health_clinic', 'jackson_howard'].includes(replacement.id!)) continue
      // Install, advance down to three, then finish next turn.
      // Unused clicks can earn money. Don't budget the income of an
      // asset replaced by this install, or assume any particular draw.
      const spare = c.clicks - 1 - (needed - 3)
      const payout = replacement ? startIncome(x, x.roots.filter(t => t !== replacement)) : income
      const budget = c.credits + spare - needed + Math.min(3, payout)
      // Leave money for the central ice and future bids. Spending
      // down to zero invites several free accesses after a score.
      const points = spec(f).points ?? 0
      const wins = c.points + points >= c.goal
      const reserve = wins || c.deck <= 5 ? 0 :
        Math.max(0, 4 - payout - Number(has(x.roots, 'sundew')))
      if (spare < 0 || budget < reserve || !site.ice.length) {
        if (waitForProtection) menu.set(a, skip)
        continue
      }
      const value = protection(x, site, budget, cardHints[f.id!]?.stealCost?.credits ?? 0, perfection)
      const loses = v.runner.points + points >= v.runner.goal
      if (value < (loses ? 7 : 5)) {
        if (waitForProtection) menu.set(a, skip)
        continue
      }
      const priority = wins ? 6 : f.id === 'nisei_mk_ii' ? 3 : points - 1
      menu.set(a, plan(21 + priority + Math.min(10, value) * 0.2 - Number(!!replacement), finish))
    }
    if (!perfection) continue
    if (f.id === 'mental_health_clinic' && !site.root.length)
      menu.set(a, plan(c.credits < 9 ? 16 : 7, 'An economy asset turns this remote into a source of credits.'))
    if (f.id === 'hedge_fund' || f.id === 'celebrity_gift' && c.hand.length >= 5)
      menu.set(a, plan(c.credits < 12 ? 17 : 7, 'Use this operation to fund ice and advancements.'))
    if (f.id === 'sundew' && !site.root.length && c.credits >= 2)
      menu.set(a, plan((c.credits < 10 ? 17 : 7) + Number(!!site.ice.length),
        'An economy asset turns this remote into a source of credits.'))
    if (!agendas.length || !remote(site) || (type !== 'ice' && !guard(f))) continue
    // Use this turn to complete one room and fund the next pair of
    // turns. Put extra layers and the unique upgrades on the same site.
    if (type === 'ice' ? site.ice.length >= 3 || (!site.ice.length && rooms.length) :
        !site.ice.length || has(x.roots, f.id!)) continue
    const next = type === 'ice' ? { ...site, ice: site.ice.concat(f) } : { ...site, root: site.root.concat(f) }
    const price = type === 'ice' ? site.ice.length : 0
    const budget = c.credits - price + c.clicks - 1 + income - Math.min(...agendas.map(left))
    if (budget < 0) continue
    const before = protection(x, site, budget + price, 0, true)
    const after = protection(x, next, budget, 0, true)
    if (after > before && after >= 3) menu.set(a, plan(12 + 0.4 * Math.min(10, after), defend))
  }
  return menu
}

export function glacierPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, c = v.corp
  // Hades can replace every mandatory draw. Trashing and shuffling
  // Marilyn can also keep the last two cards circulating indefinitely.
  const campaign = v.turn >= 30 && c.deck <= 2 &&
    (has(x.roots, 'marilyn_campaign') || has(c.hand, 'marilyn_campaign'))
  if (v.side === 'corp' && v.turn >= 30 && f && isAgenda(f) &&
      (campaign || c.scored.some(t => t.id === 'hades_fragment' && !t.suppressed))) {
    if (v.focus?.id === 'hades_fragment' && a.kind === 'select' && c.discard.includes(f))
      return plan(12 + (spec(f).points ?? 0), 'Recover the highest-value agenda from Archives.')
    const needed = left(f)
    const reason = 'Each basic advance costs one click and one credit. Meet the requirement, then score.'
    // Install a three-counter agenda alongside the next campaign.
    // Withhold counters until the following turn to conceal the prize.
    const hide = campaign && needed <= 3 && !counters(f)
    if (!hide && v.phase === 'action' && a.kind === 'advance' && needed > 0 && needed > c.clicks && c.credits >= needed)
      return plan(10, reason)
    if (v.phase === 'action' && a.kind === 'play' && !x.roots.some(isAgenda) &&
        c.credits >= 20 + needed && (hide || c.clicks === 1 + needed % 3)) {
      const site = x.server(a.server) ?? defaultServer
      if (findScoringLine(x, site, f, true)) return
      const wall = scoringDefense(x, site, c.credits - needed)
      const risk = v.runner.points + (spec(f).points ?? 0) >= v.runner.goal
      // Prefer a scoring trigger that threatens to end the game before
      // the last campaign leaves circulation.
      const hit = campaign && lethalScore(x, f, c.credits - needed)
      const score = 6 + 3 * Number(wall.stop) + Math.min(12, wall.tax) / 4 -
        Number(risk) - Number(site.root.some(t => spec(t).type === 'asset')) + Number(hide) + 7 * Number(hit)
      return plan(score, reason)
    }
  }
  if (x.easy || v.side !== 'corp') return
  const perfection = c.identity.id === rp && !c.identity.suppressed
  if (!perfection && !x.roots.some(guard) && !nisei(x)) return
  if (v.run) {
    // Save the counter for the remote unless the central access itself
    // threatens the game. Caprice resolves before the final paid window.
    if (f?.id === 'nisei_mk_ii' && a.kind === 'ability' && v.window === 'approach-server') {
      const site = x.server(v.run.server)
      if (!site) return skip
      if (site.root.some(isAgenda)) return plan(26, 'End the run before access.')
      if (!remote(site) && (x.strategy.breach(site)?.win ?? 0) < 0.45) return skip
    }
    return
  }
  if (v.phase !== 'action' || v.active !== 'corp') return
  if (perfection && f?.id === 'jackson_howard' && a.kind === 'ability' && a.abilityMode !== 'shuffle' &&
      c.hand.length >= c.handSize - 1 && c.hand.some(isAgenda)) return skip
  if (perfection && a.kind === 'credit' && c.credits < 9 && c.hand.some(isAgenda) &&
      v.servers.some(s => remote(s) && s.ice.length)) return plan(c.credits < 5 ? 8 : 5, fund)
  if (a.kind !== 'play' && a.kind !== 'advance') return
  let menu = cache.get(x)
  if (!menu) cache.set(x, menu = schedule(x, perfection))
  return menu.get(a)
}
