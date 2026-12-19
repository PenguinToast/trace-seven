import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { gripChance, type Opponent } from '../opponent.ts'
import { breakPool } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { classes, iceEffects, supports } from '../encounters.ts'
import { afterRunIncome, contestBank, publicRunCredits } from '../runEconomy.ts'
import { firstAgendaDamage, isAgenda, left, plan, spec, stealValue } from '../shared.ts'
import { engineCards } from '../traits.ts'
import { blocksByClicks, scoringDefense, serverDefense } from './defense.ts'
import { canPayHistoricalSteal, stealGrip } from '../historicalDamage.ts'
import { breakerSearch, changesRoute, installClicks, stackBreakers } from './accessBudget.ts'
import { agendaRisk, centralAccesses } from './agendaRisk.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { programFits, programPrice } from '../runner/programs.ts'
import { afterSteal, installedProgram, stealDamage, stealFee } from '../runner/targets.ts'

type Defense = ReturnType<typeof scoringDefense>

// A winning steal ends play before the reactions. Otherwise allow for
// the agenda, the Corp identity and charged first-steal damage.
export function stealBuffer(x: Context, f: Face) {
  if (x.v.runner.points + stealValue(f.id!) >= x.v.runner.goal) return 0
  return stealDamage(x, f.id!) + afterSteal(x, 0, 0).damage +
    x.roots.reduce((n, t) => n + (t.rezzed ? firstAgendaDamage(t, true) : 0), 0)
}

// Compare the two ways through a gate. Its deterrence in the ice
// placement estimate is not a mandatory credit payment.
function payableContest(x: Context, s: Server, f: Face, guard: Defense, clicks = 0, fee = 0, gain = 0, drawn = 0) {
  if (guard.stop) return false
  const cost = cardHints[f.id!]?.stealCost
  if (cost?.trashProgram && !installedProgram(x.v)) return false
  const grip = x.v.runner.hand.length + drawn - Number(!drawn && !!(clicks || gain || fee))
  const draws = Math.max(0, stealGrip(f.id!) - grip)
  if (draws > x.v.runner.deck - drawn || !canPayHistoricalSteal(x.v, f.id!, grip + draws)) return false
  const spare = 3 - clicks - (cost?.clicks ?? 0) - draws
  const price = guard.tax + (cost?.credits ?? 0) + stealFee(x, f.counters?.advancement ?? 0, s) - publicRunCredits(x.v, s)
  function funded(available: number, price: number) {
    const bank = contestBank(x.v, available)
    if (bank >= fee && bank - fee + gain >= price) return true
    if (!guard.absorb) return false
    const r = x.v.runner
    const extra = Math.max(0, guard.absorb.grip + stealBuffer(x, f) + stealGrip(f.id!) - grip - draws)
    if (extra > r.deck - drawn - draws || extra > available) return false
    const cash = contestBank(x.v, available - extra)
    const saving = Math.min(guard.absorb.tax, guard.tax - (guard.choice?.tax ?? 0) - guard.toll)
    return cash >= fee && cash - fee + gain >= price - saving
  }
  const rule = guard.choice
  if (rule) {
    return funded(spare - rule.clicks, price - rule.tax) ||
      funded(spare, price - rule.tax + rule.credits)
  }
  return funded(spare, price)
}

// Before offering the winning steal, look one card beyond the public rig.
// Each candidate must open the whole route on its own. A marked tool can
// help on only one layer and money paid after the run cannot fund entry.
function opensContest(x: Context, s: Server, f: Face, guard: Defense, budget: number, id: string) {
  const hint = cardHints[id], price = cards[id].cost ?? 0
  if (changesRoute(id, x.v)) {
    const route = serverDefense(x, s, budget, undefined, undefined, id)
    return payableContest(x, s, f, route, 0, price)
  }
  if (hint?.runIncome?.funding) return payableContest(x, s, f, guard, 0, price, hint.runIncome.funding)
  if (hint?.refill?.credits)
    return payableContest(x, s, f, guard, hint.refill.loseClick ? 2 : 1, price, hint.refill.credits)
  // The full-turn reveal forecast also budgets new hosted counters.
  if (hint?.discount?.target === 'host') return false
  return tryContestInstall(x, s, id, (alt, target, fee) => {
    const route = serverDefense(alt, target, budget)
    return payableContest(alt, target, f, route, installClicks(x, id), fee) && !blocksByClicks(alt, target, f, budget)
  })
}

export function tryContestInstall(x: Context, s: Server, id: string,
  opens: (alt: Context, target: Server, fee: number) => boolean, bank?: number): boolean {
  const hint = cardHints[id], price = cards[id].cost ?? 0
  if (breakerSearch(id)) {
    const available = bank ?? contestBank(x.v, 3 - installClicks(x, id))
    for (const { target, total } of stackBreakers(x, id)) {
      if (total <= available && tryContestInstall(x, s, target, (alt, room) => opens(alt, room, total), id === 'test_run' ? Infinity : available))
        return true
    }
    return false
  }
  const marked = hint?.discount?.target === 'marked'
  const hosted = id === 'chromatophores' || id === 'physarum_entangler' || hint?.discount?.target === 'host'
  if (!marked && !hosted && (!classes[id] || !s.ice.some(t => supports(id, t)))) return false
  if (!marked && !programFits(x.v, id)) return false
  const fee = marked ? price : programPrice(x.v, id)
  if (fee > (bank ?? contestBank(x.v, 3 - installClicks(x, id)))) return false
  // For a new Botulus the single counter projected by breakPool is
  // its install counter. It does not get a turn-start counter as well.
  const tool = { uid: 'prospective', id }
  if (hosted) return s.ice.some(host => {
    const target = { ...s, ice: s.ice.map(t => t !== host ? t :
      { ...t, hosted: [...t.hosted ?? [], tool], iceTypes: id === 'chromatophores' ? undefined : t.iceTypes }) }
    return opens({ ...x, v: { ...x.v, servers: x.v.servers.map(t => t === s ? target : t) } }, target, fee)
  })
  const next = {
    ...x, v: { ...x.v, rig: x.v.rig.concat(tool) },
    breakers: marked ? x.breakers : x.breakers.concat(tool),
  }
  return marked ? s.ice.some(t => opens({ ...next, m: { ...x.m, marks: { ...x.m.marks, [tool.uid]: t.uid } } }, s, fee)) : opens(next, s, fee)
}

export function winningContest(x: Context, s: Server, f: Face, guard: Defense, budget: number) {
  if (payableContest(x, s, f, guard)) return true
  const { opponent, v: { runner, corp } } = x
  // Audrey can spend newly drawn cards for strength. Share the grip
  // and virus counters across all layers, without guessing card titles.
  if (x.v.active === 'corp' && !x.v.run && runner.deck && opponent?.list?.audrey_v2 &&
      x.breakers.some(t => t.id === 'audrey_v2' && t.counters?.virus)) {
    const extra = x.v.rig.reduce((n, t) =>
      n + (t.suppressed || t.facedown ? 0 : cardHints[t.id!]?.extraBasicDraw ?? 0), 0)
    const spare = 3 - (cardHints[f.id!]?.stealCost?.clicks ?? 0)
    for (let clicks = 1; clicks <= spare; clicks++) {
      const drawn = Math.min(runner.deck, clicks + extra)
      const pool = breakPool(x, runner.hand.length + drawn)
      const route = serverDefense(x, s, budget, undefined, pool)
      if (pool.grip < drawn && !route.clickBreak?.required && payableContest(x, s, f, route, clicks, 0, 0, drawn))
        return true
      if (drawn === runner.deck) break
    }
  }
  // On the last encounter a lost breaker can't strand the Runner at
  // another ice. They can accept survivable damage to win immediately.
  const inner = s.ice[0]
  if (!guard.stop && inner?.rezzed && !cardHints[f.id!]?.stealCost?.trashProgram) {
    const effects = iceEffects(inner, s)
    if (effects.length && effects.every(e =>
      e && (e.trash || e.damage) && !e.end && !e.noSteal && !e.credit && !e.tag && !e.damagePerTag) &&
      runner.hand.length > effects.reduce((n, e) => n + (e?.damage ?? 0), 0)) {
      const outer = { ...s, ice: s.ice.slice(1) }
      // This separate route spends the grip on the inner layer.
      if (payableContest(x, s, f, { ...serverDefense(x, outer, budget), absorb: undefined })) return true
    }
  }
  if (!runner.hand.length || !opponent?.list) return false
  let answers = 0
  for (const id in opponent.list) {
    const copies = opponent.possible(id)
    if (!copies || !opensContest(x, s, f, guard, budget, id)) continue
    if (opponent.held?.includes(id)) return true
    answers += copies
  }
  // A score that ends the game is worth a larger risk. Exclude known
  // non-answers from the sample of grip slots with unknown contents.
  const unknown = { ...runner, hand: runner.hand.slice(opponent.held?.length ?? 0) }
  const wins = corp.points + (spec(f).points ?? 0) >= corp.goal
  return gripChance(unknown, answers) >= (wins ? 0.5 : 1 / 3)
}

// An exposed Archives steal can put the next central breach in winning
// range. Reserve both run clicks and both tolls. Keep this separate from
// the chance of winning on the breach currently in progress.
export function afterArchives(x: Context, site: Server, removed?: Face) {
  const { v } = x, { corp: c, runner: r } = v
  if (!x.opponent?.list || v.active !== 'corp' || !c.discard.some(isAgenda) ||
      (site.id !== 'hq' && site.id !== 'rd')) return
  const archives = x.server('archives')
  if (!archives) return
  const a = scoringDefense(x, archives, c.credits), b = scoringDefense(x, site, c.credits)
  if (a.stop || b.stop) return
  let spare = 2, price = a.tax + b.tax - publicRunCredits(v, site), points = r.points
  let program = installedProgram(v)
  const fee = stealFee(x, 0, archives)
  let grip = r.hand.length
  for (const f of c.discard.filter(isAgenda)) {
    const cost = cardHints[f.id!]?.stealCost
    if (!canPayHistoricalSteal(v, f.id!, grip) || (cost?.trashProgram && !program)) continue
    const clicks = spare - (cost?.clicks ?? 0), paid = price + fee + (cost?.credits ?? 0)
    if (contestBank(v, clicks) < paid) continue
    price = paid
    spare = clicks
    if (cost?.trashProgram) program = false
    grip -= stealGrip(f.id!)
    points += stealValue(f.id!, true)
  }
  if (points === r.points || points >= r.goal) return
  return agendaRisk({ ...v, runner: { ...r, points } }, site, centralAccesses(v, site), removed, id => {
    const cost = cardHints[id]?.stealCost
    return canPayHistoricalSteal(v, id, grip) && (!cost?.trashProgram || program) &&
      contestBank(v, spare - (cost?.clicks ?? 0)) >= price + stealFee(x, 0, site) + (cost?.credits ?? 0)
  }, x.rd)
}

// Only one event can start the run. Discount the cost by the chance
// of a rebate in an unknown grip, never by every copy on the list.
export function runRebate(x: Context, opponent: NonNullable<Opponent>, s: Server, toll: number, price: number) {
  const { runner } = x.v
  let copies = 0, savings = 0
  for (const id in opponent.list) {
    const income = cardHints[id]?.runIncome
    if (!income) continue
    const fee = cards[id].cost ?? 0
    // Money on success can pay a steal fee but cannot get through ice.
    const upfront = Math.max(toll, price - (income.success ?? 0))
    if (fee + Math.max(0, upfront - (income.funding ?? 0)) > runner.credits + 3) continue
    const n = opponent.possible(id)
    savings += n * (Math.min(price, income.funding ?? 0) + (income.success ?? 0) + afterRunIncome(id, s) - fee)
    copies += n
  }
  if (!copies) return 0
  return gripChance(runner, copies) * savings / copies
}

// One fewer random card in HQ can mean a guaranteed prize on another
// run. Move the actual copy, keeping R&D's remaining counts intact.
export function installDanger(x: Context, s: Server, f: Face, credits: number, advances = 0) {
  const { v } = x
  const agenda = { ...f, counters: { ...f.counters, advancement: (f.counters?.advancement ?? 0) + advances } }
  const replaced = s.root.filter(t => spec(t).type === 'asset')
  const root = s.root.filter(t => !replaced.includes(t)).concat(agenda)
  const room = { ...s, root }
  const servers = v.servers.filter(t => t.id !== s.id).concat(room)
  const corp = { ...v.corp, hand: v.corp.hand.filter(t => t.uid !== f.uid), credits,
    discard: v.corp.discard.concat(replaced) }
  return centralDanger({ ...x, v: { ...v, corp, servers }, roots: servers.flatMap(t => t.root) })
}

// Compare leaving this particular agenda in HQ with a funded score next turn.
export function centralRace(
  x: Context, s: Server, f: Face, guard: Defense, reserve: number, points: number, relief: number,
) {
  const { opponent, v: { corp: c, runner: r } } = x
  if (!opponent?.list || x.v.phase !== 'action' || !c.hand.includes(f) || x.roots.some(isAgenda)) return
  if (c.clicks > 1 && payableContest(x, s, f, guard)) return
  const hq = centralExposure(x, 'hq')
  if (relief < 0.2 && hq.hit < 0.5 && centralExposure(x, 'rd').hit < 0.5) return
  const after = centralExposure(x, 'hq', f)
  const wins = c.points + points >= c.goal
  if (!winningContest(x, s, f, guard, reserve))
    return plan(11 + Number(wins) + 0.45 * points + 0.1 * relief, 'Move the agenda to a safer remote before repeated central runs.')

  // Use spare clicks for income or a better defense. A last-click
  // install stays unadvanced and can still score next turn.
  const prize = stealValue(f.id!)
  if (c.clicks !== 1 || r.points + prize >= r.goal) return
  const movesRisk = relief >= 0.2 || hq.hit - after.hit >= 0.2
  const favorable = wins || points > prize || f.id === 'oracle_thinktank'
  if (favorable ? guard.tax < 2 : !movesRisk || r.points < 2) return
  const steal = cardHints[f.id!]?.stealCost
  const toll = Math.max(0, guard.toll - publicRunCredits(x.v, s))
  const price = toll + (steal?.credits ?? 0)
  const burden = price + (steal?.clicks ?? 0) - runRebate(x, opponent, s, toll, price)
  if (!favorable && burden < Math.max(3, prize)) return
  return plan(5 + Number(favorable) + 2 * relief + 0.1 * Math.min(8, burden),
    'Threaten a score before repeated central runs, leaving the Runner short of victory if they contest.')
}

// A contest can cost a setup turn even when the remote isn't safe.
// Keep the score payable if ignored and don't offer a winning steal.
export function forceContest(
  x: Context, s: Server, f: Face, guard: ReturnType<typeof scoringDefense>, reserve: number, advances: number,
) {
  const { opponent, v: { corp: c, runner: r } } = x
  if (!opponent?.list || x.v.phase !== 'action' || !c.hand.includes(f) || x.roots.some(isAgenda) ||
      r.points + stealValue(f.id!) >= r.goal) return false
  const toll = guard.toll - publicRunCredits(x.v, s)
  const steal = cardHints[f.id!]?.stealCost
  const first = toll + (steal?.credits ?? 0)
  if (first < 4) return false
  const burden = first - runRebate(x, opponent, s, toll, first) + (steal?.clicks ?? 0)
  // Two runs leave six clicks for basic credits. Forcing four of them
  // into rebuilding is worth a second attempt with the same rezzed ice.
  if (toll >= 5 && burden + toll >= r.credits + 4 &&
      c.hand.some(t => t !== f && isAgenda(t) && left(t) <= Math.min(5, reserve - guard.paid))) return true
  // A run and two clicks of funding interrupt setup on their own.
  // Without a follow-up, avoid paying to reveal the scoring attempt
  // unless ignoring it would lose the game.
  if (burden < r.credits + 2) return false
  if (c.points + (spec(f).points ?? 0) >= c.goal) return true
  return !advances && Object.keys(opponent.list).some(id => opponent.possible(id) &&
    (engineCards.has(id) || cardHints[id]?.access || cardHints[id]?.discount))
}
