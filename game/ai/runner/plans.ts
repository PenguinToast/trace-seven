import { installExtra, installOptions, projectInstall } from './installEffects.ts'
import { cards } from '../../catalog.ts'
import { msg, serverName } from '../../engine/messages.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, price } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { hqDensity } from './closing.ts'
import { coreCost, lethalCore, sufferedCore } from './core.ts'
import { basicCards } from './draw.ts'
import { missionRun } from './mission.ts'
import { pointsInReach } from './prizes.ts'
import { programFits, programPrice } from './programs.ts'
import { run, unlockRemote } from './runs.ts'
import { installedProgram, offeredRoutes, suitable } from './targets.ts'
import { counters, has, isAgenda, plan, type Pick, remote, spec } from '../shared.ts'

// On the last Corp click, compare damage prevention with funding the
// next attack. Don't assume any particular card survives random damage.
// Give the paying line three basic income clicks before ruling it out.
export function saveForWinningRun(x: Context, damage: number, price: number) {
  const { v } = x, r = v.runner, need = r.goal - r.points
  if (!x.opponent?.list || v.active !== 'corp' || v.corp.clicks || r.hand.length < damage) return false
  const sites = v.servers.filter(s => pointsInReach(x, s) >= need && s.ice.every(f => f.rezzed))
  if (!sites.length) return false
  const next = { ...x, m: { ...x.m, success: false, reached: {}, runs: {} } }
  function wins(hand: Face[], credits: number, clicks: number) {
    const state: Context = { ...next, v: { ...v, phase: 'action', active: 'runner',
      successfulRun: undefined, runner: { ...r, hand, credits, clicks } } }
    return sites.some(s => (run(state, s).prize ?? 0) >= need)
  }
  if (!wins([], r.credits, 4)) return false
  for (let bank = 0; bank <= 3; bank++)
    if (wins(r.hand, r.credits - price + bank, 4 - bank)) return false
  return true
}

function swapPriority(x: Context, server: Server) {
  if (server.id === 'rd') return has(x.v.rig, 'conduit') ? 4 : 2
  if (server.id === 'hq') return hqDensity(x) >= 1 / 3 ? 5 : has(x.v.rig, 'docklands_pass') ? 3 : 1.8
  if (remote(server)) return server.root.some((f) => counters(f) > 0) ? 3 : 1
  return 0
}

// Evaluate Tāo's two picks together. On the second pick the first ice is
// absent from the options, so hints and resumed games need no extra memory.
export function taoSwap(x: Context) {
  const { v } = x
  const options = new Map(v.actions.filter((a) => a.kind === 'select' && a.card).map((a) => [a.card, a]))
  if (!options.size) return
  const decline = v.actions.find((a) => a.kind === 'choice' && !a.card)
  const pieces = v.servers.flatMap((server) => {
    const priority = swapPriority(x, server)
    return server.ice.map((ice) => ({
      action: options.get(ice.uid),
      server,
      priority,
      cost: !ice.id ? 4 : Math.min(9, price(x, ice, server)),
    }))
  })
  const pinned = pieces.filter((p) => !p.action)
  let best = decline && { action: decline, ...plan(0, 'Keep the current routes open.') }
  const fixed = !decline || v.focus?.id === 'sipa'
  if (fixed && pinned.length !== 1) return
  for (const a of pieces) {
    if (!a.action) continue
    for (const b of fixed ? pinned : pieces) {
      if (a.server === b.server || (!fixed && !b.action)) continue
      const score = (a.cost - b.cost) * (a.priority - b.priority)
      const target = a.priority > b.priority ? a.server : b.server
      if (!best || score > best.score)
        best = { action: a.action, ...plan(score, msg('Move costly ice away from {0}.', serverName(target.label))) }
    }
  }
  return best
}

function preparationSteps(x: Context, needProgram: boolean) {
  const { v } = x
  type Step = { a: Action; income: number; draw?: boolean; use?: Face; install?: Face }
  const steps: Step[] = []
  for (const a of v.actions) {
    const f = x.face(a.card)
    if (a.kind === 'credit') steps.push({ a, income: 1 })
    if (a.kind === 'draw') steps.push({ a, income: 0, draw: true })
    if (!f?.id) continue
    if (a.kind === 'ability' && f.id === 'pennyshaver') steps.push({ a, income: 1 + counters(f, 'credit') })
    if (a.kind === 'ability' && f.id === 'telework_contract') steps.push({ a, income: 3 })
    if (a.kind !== 'play' || lethalCore(v.runner, f.id, true)) continue
    // This plan keeps the entire rig. It cannot assume both a new program
    // and every existing program if installing it forces a memory trash.
    if (cards[f.id].type === 'program' &&
        (v.runner.memory ?? 0) + (cards[f.id].memory ?? 0) > (v.runner.maxMemory ?? 4)) continue
    const refill = cardHints[f.id]?.refill
    if (refill?.credits && !refill.loseClick && (x.opponent?.list || f.id === 'sure_gamble' || f.id === 'strike_fund'))
      steps.push({ a, use: f, income: refill.credits - (a.creditCost ?? spec(f).cost ?? 0) })
    if ((classes[f.id] && !has(v.rig, f.id)) || (needProgram && spec(f).type === 'program') ||
        (f.id === 'gourmand' && !has(v.rig, f.id) && x.roots.some(t => t.id === 'clearinghouse' || t.id === 'magistrate_revontulet')))
      steps.push({ a, use: f, install: f, income: -(a.creditCost ?? spec(f).cost ?? 0) })
  }
  return steps
}

// Work backwards from visible winning points. Price at most three setup
// clicks, one breaker and one income play, followed by the actual run.
// Only an offered first step can be chosen. The same search ranks the
// breaker's printed options once a tutor has actually opened.
export function prepareWin(x: Context, best: Pick): Pick {
  const { v } = x, r = v.runner, need = r.goal - r.points
  const search = v.phase === 'choice' && cardHints[v.focus?.id ?? '']?.findBreaker &&
    v.actions.some(a => a.kind === 'select')
  if (!x.opponent?.list || v.run || v.active !== 'runner' || (!search && v.phase !== 'action') ||
      r.clicks < (search ? 1 : 2) || (best.prize ?? 0) >= need) return best
  const targets = v.servers.filter(s => pointsInReach(x, s) >= need &&
    (search || v.actions.some(a => a.kind === 'run' && a.server === s.id)))
  if (!targets.length) return best
  const credit = v.actions.find(a => a.kind === 'credit')
  const stack = !search && r.hand.some(f => cardHints[f.id!]?.findBreaker) ? remainingDeck(v) : undefined
  type Setup = { id: string; card?: Face; action?: Action; tutor?: boolean }
  const setups: Setup[] = search ? [] : [{ id: '' }]
  if (search) {
    for (const action of v.actions) if (action.kind === 'select' && action.id && classes[action.id])
      setups.push({ id: action.id, action, tutor: true })
  } else {
    for (const card of r.hand) {
      const id = card.id!, action = v.actions.find(a => a.kind === 'play' && a.card === card.uid && !a.secondary)
      if (classes[id] || (!installedProgram(v) && spec(card).type === 'program' && !spec(card).subtypes.includes('trojan')))
        setups.push({ id, card, action })
      if (cardHints[id]?.findBreaker && stack)
        for (const target in stack) if (stack[target] && classes[target])
          setups.push({ id: target, card, action, tutor: true })
    }
  }
  const payments = [undefined, ...preparationSteps(x, false).filter(step => step.draw || step.income > 1)]
  for (const { id, card, action, tutor } of setups) {
    if (id && (!programFits(v, id) || has(v.rig, id))) continue
    const fee = tutor && card ? action?.creditCost ?? spec(card).cost ?? 0 : 0
    const price = id ? (!tutor ? action?.installCost ?? action?.creditCost : undefined) ?? programPrice(v, id) : 0
    const damage = coreCost(id)
    const freeInstall = tutor && (search ? v.focus?.id : card?.id) !== 'special_order' && (x.m.success || v.successfulRun) && (!search || r.credits >= price)
    const clicks = Number(!!card) + Number(!!tutor && !freeInstall)
    const installed: Face = { uid: card?.uid ?? '', id }
    if (cardHints[id]?.coreStrength) installed.strength = (cards[id].strength ?? 0) + sufferedCore(r) + damage
    for (const choice of id ? installOptions(x, installed) : [undefined]) for (const pay of payments) {
      if (pay?.use && pay.use === card) continue
      const hand = r.hand.filter(t => t !== card && t !== pay?.use)
      const drawn = basicCards(x, Number(!!pay?.draw))
      for (let i = 0; i < drawn; i++) hand.push({ uid: '' })
      if (hand.length < damage) continue
      const spent = clicks + Number(!!pay)
      const cash = r.credits - price - installExtra(installed, choice) - fee + (pay?.income ?? 0)
      const limit = Math.min(3, r.clicks - 1) - spent
      for (let bank = Math.max(0, -cash); bank <= limit; bank++) {
        const first = search ? action : pay?.a ?? (bank ? credit : action)
        if (!first) continue
        const runner = { ...r, hand: hand.slice(damage), credits: cash + bank, clicks: r.clicks - spent - bank,
          handSize: r.handSize - damage, deck: r.deck - drawn }
        const funded = { ...x, v: { ...v, runner, phase: 'action' as const } }
        const next = id ? projectInstall(funded, installed, choice) : funded
        // A random core hit might discard an event. Never rely on it
        // surviving to fund or widen the run.
        const events = damage ? [] : runner.hand.flatMap(f => f.id && cards[f.id].subtypes.includes('run') &&
          (cards[f.id].cost ?? 0) <= runner.credits && !lethalCore(runner, f.id, true) &&
          !(r.tags && cardHints[f.id]?.access?.requiresUntagged) ? [f.id] : [])
        for (const target of targets) for (const via of ['', ...events]) {
          const s = next.server(target.id)!
          if (via && !suitable(next, via, s)) continue
          const line = run(next, s, via)
          if ((line.prize ?? 0) < need) continue
          const score = line.score - spent - bank - Number(!!id) * 0.1
          if (score > best.score) best = {
            action: first, installChoice: !tutor && first === action ? choice : undefined,
            prize: line.prize, breachServer: s.id,
            ...plan(score, msg('Prepare to steal enough agenda points from {0} to win this turn.', serverName(s.label))),
          }
        }
      }
    }
  }
  return best
}

// Look ahead at short, affordable lines on the public board. Unknown draws
// count toward surviving damage but are never assumed to be a specific card.
// The next decision always re-plans from the actual observation.
export function prepareRemote(x: Context, best: Pick) {
  const { v } = x
  if (v.runner.clicks < 2 || v.phase !== 'action' || v.run ||
      (x.opponent?.list && (best.prize ?? 0) >= v.runner.goal - v.runner.points)) return best
  let targets = v.servers.filter(
    (s) =>
      (s.id === 'hq' && hqDensity(x) >= 1 / 3) ||
      (remote(s) && s.root.some((c) => isAgenda(c) || (!c.id && !x.m.checked?.includes(c.uid)) ||
        (x.hard && (cardHints[c.id!]?.localScoreDiscount || c.id === 'clearinghouse' || c.id === 'magistrate_revontulet')))) ||
      ((v.mission || v.heist) && missionRun(x, s)),
  )
  if (x.skirmish) {
    const perfection = !!cardHints[v.corp.identity.id!]?.requiresCentralRun && !v.corp.identity.suppressed
    const blocked = targets.filter(s => remote(s) &&
      (perfection || s.root.some(t => t.id === 'off_the_grid' && t.rezzed && !t.suppressed)) &&
      !v.actions.some(a => a.kind === 'run' && a.server === s.id))
    if (blocked.length) {
      best = unlockRemote(x, blocked, best)
      targets = targets.filter(site => !blocked.includes(site))
    }
  }
  if (!targets.length) return best
  // Compare running now with a run after installing a breaker, funding the
  // run, or drawing against an ambush. Second steps model only basic actions.
  const routes = targets.map(site => ({
    site,
    events: x.opponent?.list ? offeredRoutes(x, site) : ['', ...['overclock', 'tread_lightly', 'bravado']
      .filter(id => has(v.runner.hand, id) && suitable(x, id, site))],
  }))
  const more = x.hard && v.runner.clicks > 2 ? ['', 'credit', 'draw'] : ['']
  const needsProgram = (s: Server) => s.root.some(f => cardHints[f.id!]?.stealCost?.trashProgram)
  const needProgram = targets.some(needsProgram) && !installedProgram(v)
  for (const step of preparationSteps(x, needProgram)) {
    const damage = x.opponent?.list && step.install ? coreCost(step.install.id!) : 0
    const h = v.runner.hand.filter((f) => f !== step.use).slice(damage)
    const drawn = basicCards(x, Number(!!step.draw))
    for (let i = 0; i < drawn; i++) h.push({ uid: '' })
    for (const choice of step.install ? installOptions(x, step.install) : [undefined]) for (const extra of more) {
      const moreCards = extra === 'draw' ? basicCards(x, 1 + Number(!!step.draw)) - drawn : 0
      if (extra === 'draw' && !moreCards) continue
      const runner = {
        ...v.runner,
        credits: v.runner.credits + step.income + Number(extra === 'credit') - (step.install ? installExtra(step.install, choice) : 0),
        hand: moreCards ? h.concat(Array.from({ length: moreCards }, () => ({ uid: '' }))) : h,
        deck: x.opponent?.list ? v.runner.deck - drawn - moreCards : v.runner.deck,
        clicks: v.runner.clicks - 1 - Number(!!extra),
      }
      // An extra credit clicked after installing can't pay the install fee.
      if (runner.credits < Number(extra === 'credit')) continue
      const funded = { ...x, v: { ...v, runner } }
      const next = step.install ? projectInstall(funded, step.install, choice) : funded
      for (const { site, events } of routes) {
        const s = next.server(site.id)!
        for (const event of events) {
          if (event && (damage || (cards[event].cost ?? 0) > runner.credits || !has(runner.hand, event) ||
              cardHints[event]?.firstAction || cards[event].subtypes.includes('priority') ||
              cards[event].subtypes.includes('double') && runner.clicks < 2))
            continue
          const line = run(next, s, event)
          const score = line.score - (step.income > 1 ? 0.55 : 0.95) - (extra ? 1 : 0)
          if (score > best.score) {
            const drawFirst = x.opponent?.list && extra === 'draw' && v.actions.find(a => a.kind === 'draw')
            best = {
              action: drawFirst || step.a, window: line.window, breachServer: s.id,
              prize: line.prize, installChoice: drawFirst ? undefined : choice,
              ...plan(score,
                (v.mission && !remote(s)) || v.heist?.targets.includes(s.id)
                  ? msg('Prepare to breach {0} for this objective.', serverName(s.label))
                  : s.id === 'hq'
                    ? 'Prepare to breach HQ. It could hold enough agenda points to win.'
                    : step.draw || drawFirst
                      ? 'Draw before the run to survive damage from a possible ambush.'
                      : step.install && needProgram && needsProgram(s)
                        ? 'Install a program to pay the agenda’s steal cost.'
                        : step.install?.id === 'gourmand'
                          ? 'Install Gourmand to trash that card without spending credits.'
                          : step.install
                            ? 'Install a matching breaker before contesting the scoring remote.'
                            : 'Fund an attack on this remote before the Corp gets another turn.'),
            }
          }
        }
      }
    }
  }
  return best
}
