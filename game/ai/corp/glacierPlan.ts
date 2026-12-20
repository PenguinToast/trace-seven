import type { Context } from '../context.ts'
import { baseDesign } from '../../reboot.ts'
import { iceFee } from '../encounters.ts'
import { traceBoostNeeded } from '../trace.ts'
import { assetTriggers, cardHints } from '../../registry.ts'
import { contestBank, extraRunnerClicks, publicRunCredits } from '../runEconomy.ts'
import { counters, has, isAgenda, left, plan, remote, skip, spec, type Plan } from '../shared.ts'
import type { Face, Action, Server } from '../../types.ts'
import { alternateAccesses } from './agendaRisk.ts'
import { centralExposure } from './centralAccess.ts'
import { losesStop, scoringDefense } from './defense.ts'
import { defaultServer, findScoringLine, lethalScore } from './scoring.ts'
import { cashGain, startIncome } from './turnAssets.ts'

function guard(f: Face) {
  if (f.suppressed || spec(f).type !== 'upgrade') return
  const h = cardHints[f.id!]
  if (h?.psi === 'endRun') return 'psi'
  if (h?.restrictAccessTrace !== undefined) return 'trace'
}
const nisei = (x: Context) => x.v.corp.scored.reduce((n, f) =>
  n + (f.id === 'nisei_mk_ii' && !f.suppressed ? counters(f, 'agenda') : 0), 0)
const fund = 'Ice only protects your agenda if you can pay its rez cost.'
const defend = 'Protect a remote before installing an agenda. Keep credits available to rez this ice.'
const finish = 'Keep the remote funded and finish this agenda on your next turn.'
const cache = new WeakMap<Context, Map<Action, Plan>>()

// Postpone a draw or scoring engine when its rez would leave the
// central ice unfunded. It can still be rezzed at the start of next turn.
const support = new Set(assetTriggers.action)
function reserveIce(x: Context, price: number) {
  const { corp: c, servers } = x.v
  return price > 0 && servers.some(s => (s.id === 'rd' || s.id === 'hq' && c.hand.some(isAgenda)) &&
    !s.ice.some(t => t.rezzed) && losesStop(x, s, s.ice, c.credits, c.credits - price))
}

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
  // A solvent Runner can afford a one-time steal fee without even
  // breaking damage subs. It matters most at the edge of their bank.
  const tax = wall.tax + Math.min(2, steal / 2)
  let value = blocked ? 7 : Math.min(wall.tax + steal < bank / 2 ? 4 : 5, tax)
  let cash = budget - wall.paid
  for (const kind of ['psi', 'trace']) {
    const f = s.root.find(t => guard(t) === kind)
    if (!f || (spec(f).unique && x.roots.some(t => t !== f && t.rezzed && baseDesign(t.id!) === baseDesign(f.id!)))) continue
    const fee = f.rezzed ? 0 : spec(f).cost ?? 0
    if (cash < fee) continue
    cash -= fee
    if (kind === 'psi') {
      // A contested bid is never a certain stop. Count the upgrade
      // only when we can afford to vary the bid.
      if (cash > 0) value += 2 + Number(cash > 1)
      cash -= Math.min(2, cash)
    } else {
      const boost = traceBoostNeeded(v, cardHints[f.id!]!.restrictAccessTrace!)
      if (cash >= boost + bank - r.credits - wall.toll - steal) value += 3
    }
  }
  return value + Math.min(2, attempts - 1)
}

// Install, advance down to three, then finish next turn. A preparatory
// install consumes one click and the price of extending the server.
function scoreWindow(x: Context, site: Server, f: Face, perfection: boolean, prep?: number) {
  const { v } = x, c = v.corp
  const needed = left(f), points = spec(f).points ?? 0
  const spare = c.clicks - Number(prep !== undefined) - 1 - (needed - 3)
  if (spare < 0 || !site.ice.length) return
  const wins = c.points + points >= c.goal
  // Don't divert the first central wall if the Runner can still farm
  // an unguarded R&D or steal other agendas left in HQ.
  if (prep !== undefined && !wins && (!x.server('rd')?.ice.length ||
      !x.server('hq')?.ice.length && c.hand.some(t => t !== f && isAgenda(t)))) return
  const replacement = site.root.find(t => spec(t).type === 'asset')
  if (replacement && !['sundew', 'mental_health_clinic', 'jackson_howard'].includes(baseDesign(replacement.id!))) return
  // Only the surviving assets can fund the next three advances.
  const roots = replacement ? x.roots.filter(t => t !== replacement) : x.roots
  const payout = startIncome(x, roots)
  const budget = c.credits - (prep ?? 0) + spare - needed + Math.min(3, payout)
  const reserve = wins || c.deck <= 5 ? 0 :
    Math.max(0, 4 - payout - Number(has(roots, 'sundew')))
  if (budget < reserve) return
  const value = protection(x, site, budget, cardHints[f.id!]?.stealCost?.credits ?? 0, perfection)
  const loses = v.runner.points + points >= v.runner.goal
  if (value < (loses || prep !== undefined ? 7 : 5)) return
  const priority = wins ? 6 : f.id === 'nisei_mk_ii' ? 3 : points - 1
  return 21 + priority + Math.min(10, value) * 0.2 - Number(!!replacement)
}

function schedule(x: Context, perfection: boolean) {
  const { v } = x, c = v.corp
  const menu = new Map<Action, Plan>()
  const agendas = c.hand.filter(t => isAgenda(t) && left(t) >= (perfection ? 3 : 4) && left(t) <= 5)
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
        (site.id === 'rd' || c.hand.some(isAgenda) && (site.id === 'hq' ||
          site.id === 'archives' && alternateAccesses(v, site, c.points, 'hq')))) {
      const wall = scoringDefense(x, { ...site, ice: [f] }, c.credits + c.clicks - 1)
      if (wall.tax >= 1 || wall.stop) {
        // RP encourages central runs. Several breaches can sample a
        // thin HQ while an unchanged R&D keeps showing the same card.
        // Sneakdoor spends its run on Archives to reach that same HQ.
        const pile = site.id === 'rd' ? 'rd' : 'hq'
        const exposed = centralExposure(x, pile, f)
        // The next mandatory draw refreshes the top of R&D.
        const draw = pile === 'rd' && exposed.distinct ? exposed.hit / exposed.distinct : 0
        const pressure = x.opponent?.list ? exposed.hit + exposed.win + draw :
          Number(pile === 'hq' && c.hand.filter(isAgenda).length > 1)
        const weight = Number(wall.stop) + Math.min(5, wall.tax) * 0.3 - wall.paid * 0.25
        menu.set(a, plan(18 + weight + pressure,
          site.id === 'archives' ? 'Guard Archives to cut off a route past the ice on HQ and R&D.' :
          pile === 'rd' ? 'Force the Runner to deal with ice before seeing your next draw.' :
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
      if (findScoringLine(x, site, f, true)) continue
      const score = scoreWindow(x, site, f, perfection)
      if (score !== undefined) menu.set(a, plan(score, finish))
      else if (waitForProtection && left(f) > 3) menu.set(a, skip)
    }
    if (!perfection) continue
    if (f.id === 'mental_health_clinic' && !site.root.length)
      menu.set(a, plan(c.credits < 9 ? 16 : 7, 'An economy asset turns this remote into a source of credits.'))
    if (cashGain(x, a, f) >= 3 || f.id === 'celebrity_gift' && c.hand.length >= 5) {
      // With an install click left, bank the transaction before choosing
      // the ice. A double can reveal up to five cards before HQ thins.
      const first = c.credits < 9 && c.clicks > (f.id === 'celebrity_gift' ? 2 : 1)
      menu.set(a, plan(first ? 22 : c.credits < 12 ? 17 : 7, 'Use this operation to fund ice and advancements.'))
    }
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
    if (after <= before || after < 3) continue
    let priority = 12 + 0.4 * Math.min(10, after)
    // A funded stop this click may open a two-turn score immediately.
    // Don't spend the click on a small improvement to an adequate room.
    if (after >= 7 && before < 7 && c.clicks > 1) for (const t of agendas) {
      const score = scoreWindow(x, next, t, true, price)
      if (score !== undefined) priority = Math.max(priority, score - 2)
    }
    menu.set(a, plan(priority, defend))
  }
  return menu
}

// With an empty stack the Runner can sit on the same rig indefinitely.
// Contest the remaining points if every installed defense, the advances
// and the usual late-game reserve are funded. Count the installed agenda
// after it leaves HQ so the plan can continue over several turns.
function canRace(x: Context, f: Face) {
  const { v } = x, c = v.corp
  let bank = c.credits - 20 - left(f)
  if (v.runner.deck !== 0 || bank < 0) return false
  const points = [...c.hand, ...x.roots].reduce((n, t) => n + (isAgenda(t) ? spec(t).points ?? 0 : 0), c.points)
  if (points < c.goal) return false
  for (const s of v.servers) {
    for (const ice of s.ice) if (!ice.rezzed) bank -= iceFee(x, ice, s)
    for (const t of s.root) if (!t.rezzed && !isAgenda(t)) bank -= spec(t).cost ?? 0
  }
  return bank >= 0
}

export function glacierPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, c = v.corp
  // Hades can replace every mandatory draw. Trashing and shuffling
  // Marilyn can also keep the last two cards circulating indefinitely.
  const campaign = v.turn >= 30 && c.deck <= 2 &&
    (has(x.roots, 'marilyn_campaign') || has(c.hand, 'marilyn_campaign'))
  if (v.side === 'corp' && v.turn >= 30 && f && isAgenda(f) &&
      (campaign || c.scored.some(t => t.id === 'hades_fragment' && !t.suppressed) ||
        (a.kind === 'play' || a.kind === 'advance') && canRace(x, f))) {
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
  const perfection = !!cardHints[c.identity.id!]?.requiresCentralRun && !c.identity.suppressed
  if (!perfection && !x.roots.some(guard) && !nisei(x)) return
  if (perfection && a.kind === 'rez' && f && support.has(f.id!) &&
      reserveIce(x, a.creditCost ?? spec(f).cost ?? 0)) return skip
  if (v.run) {
    // Caprice must rez before passing the last ice. If that ice can
    // end the run by itself, keep enough for next turn's scoring clicks.
    if (a.kind === 'rez' && f && guard(f) === 'psi' && v.run.position === 1 && !v.runSource) {
      const site = x.server(v.run.server)
      const target = site?.root.find(isAgenda)
      const ice = site?.ice[0]
      if (site?.root.includes(f) && target && left(target) <= 3 && ice &&
          (ice.rezzed || v.actions.some(t => t.kind === 'rez' && t.card === ice.uid))) {
        const budget = c.credits - Math.max(0, 2 * left(target) - 3 - startIncome(x))
        const last = { ...site, root: [], ice: site.ice.slice(0, 1) }
        const wall = scoringDefense(x, last, c.credits)
        if (wall.stop && wall.paid + (spec(f).cost ?? 0) > budget) return skip
      }
    }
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
  if (perfection && f && baseDesign(f.id!) === 'jackson_howard' && a.kind === 'ability' && a.abilityMode !== 'shuffle' &&
      c.hand.length >= c.handSize - Number(c.clicks <= 1) && c.hand.some(isAgenda)) return skip
  if (perfection && a.kind === 'credit' && c.credits < 9 && c.hand.some(isAgenda) &&
      v.servers.some(s => remote(s) && s.ice.length)) return plan(c.credits < 5 ? 8 : 5, fund)
  if (a.kind !== 'play' && a.kind !== 'advance') return
  let menu = cache.get(x)
  if (!menu) cache.set(x, menu = schedule(x, perfection))
  return menu.get(a)
}
