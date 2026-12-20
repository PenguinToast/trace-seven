import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import { context, type Context } from './context.ts'
import { corpPolicy, hardReserve } from './corp/actions.ts'
import { alternateAccesses } from './corp/agendaRisk.ts'
import { defaultServer } from './corp/scoring.ts'
import { classes, iceFee, supports } from './encounters.ts'
import { coreCost } from './runner/core.ts'
import { basicCards, freeRefill } from './runner/draw.ts'
import { canRecover, clicksToClear, scoreExposure, successDraw } from './runner/targets.ts'
import { isAgenda, type Pick, remote, stealValue } from './shared.ts'

// Return net hand growth. A draw event costs a card and some events
// sacrifice a click unless played last.
function growth(x: Context, { action: a }: Pick) {
  const hint = cardHints[a.id ?? ''], p = x.v[x.v.side]
  if (a.kind === 'draw') return x.v.side === 'runner' ? basicCards(x, 1) : Math.min(p.deck, 1)
  if (a.kind === 'ability') return Math.min(p.deck, hint?.clickDraw ?? 0)
  if (a.kind === 'play' && !hint?.refill?.loseClick)
    return Math.min(p.deck, hint?.drawRemainingClicks ? p.clicks - 1 : hint?.refill?.draw ?? 0) - 1
  return 0
}

// Count distinct, productive uses for the remaining clicks. Several
// destinations for one ice or one run still represent a single play.
// Reserve time to unlock income and clear tags before treating clicks
// as spare. Unknown draws never fund the rest of a proposed sequence.
function committed(x: Context, picks: Pick[], best: Pick) {
  const { v } = x, p = v[v.side]
  const runner = v.side === 'runner'
  let slots = 0, cash = p.credits, played = 0
  const clear = runner && p.tags ? clicksToClear(p.tags, p.credits) : 0
  if (clear && clear <= p.clicks) {
    slots += clear
    cash = Math.max(0, cash - 2 * p.tags!)
  }
  const seen = new Set<string>()
  for (const pick of [best, ...picks]) {
    const a = pick.action, id = a.id ?? ''
    if (a !== best.action && pick.score < (runner ? 4.3 : 4.7)) continue
    if (a.kind !== 'run' && a.kind !== 'play' && !(a.kind === 'ability' && a.clickCost)) continue
    if (growth(x, pick) > 0) continue
    const attack = a.kind === 'run' || cards[id]?.subtypes.includes('run') || !!a.runTargets
    const key = attack ? 'run' : id
    if (seen.has(key)) continue
    const price = a.installCost ?? a.creditCost ?? 0
    if (price > cash || (a !== best.action && cardHints[id]?.firstAction)) continue
    seen.add(key)
    slots += a.clickCost ?? 1
    played += Number(a.kind === 'play')
    cash += (a.kind === 'play' ? cardHints[id]?.refill?.credits ?? 0 : 0) - price
    if (slots >= p.clicks) return { slots, played }
  }
  if (best.action.kind === 'credit') {
    for (const f of p.hand) {
      const payment = cards[f.id!]?.cost ?? 0, income = cardHints[f.id!]?.refill?.credits
      const gap = payment - p.credits
      if (income && income > payment && gap > 0 && gap < p.clicks) {
        slots += gap + 1
        played++
        cash += gap + income - payment
        break
      }
    }
  }
  if (!runner) {
    // An affordable install only protects a server if we can rez the
    // layer. Budget basic credits for the most expensive live route.
    const next = best.action, ice = cards[next.id!]?.type === 'ice' && x.face(next.card)
    let reserve = ice ? cards[ice.id!].cost ?? 0 : 0
    for (const s of v.servers) {
      if (s.id === 'archives' && !v.corp.discard.some(isAgenda)) continue
      let price = ice && next.server === s.id ? iceFee(x, ice, s) : 0
      for (const f of s.ice) if (!f.rezzed) price += iceFee(x, f, s)
      reserve = Math.max(reserve, price)
    }
    // Holding an agenda with adequate cover, the ordinary Corp policy
    // would bank for defense before drawing. Project the size of HQ
    // *after* the planned plays, including opening a new remote.
    if (p.hand.some(isAgenda) && p.hand.length - played >= 3)
      reserve = Math.max(reserve + 3, hardReserve)
    slots += Math.min(p.clicks, Math.max(0, reserve - cash))
  }
  return { slots, played }
}

// Two ice installs can compete for the same empty server. Reprice the
// remaining offers after each plain install or credit gain. Only move a
// later basic draw up when it would beat the other uses of that click.
// Stop at effects with choices, hidden outcomes or a live scoring window.
function expectsDraw(x: Context, best: Pick, picks: Pick[], draw: Pick) {
  let a = best.action
  let v = x.v
  if (v.corp.hand.some(isAgenda) || v.corp.clicks > 3) return false
  const credit = picks.find(t => t.action.kind === 'credit')?.action
  if (!credit) return false
  for (let i = 0; i < 2 && v.corp.clicks > 1; i++) {
    const c = { ...v.corp, clicks: v.corp.clicks - 1 }
    let servers = v.servers
    if (a.kind === 'credit') {
      c.credits++
      // Credit gains can unlock a play missing from the original menu.
      if (c.hand.some(f => cardHints[f.id!]?.refill?.credits && cards[f.id!].cost === c.credits)) return false
    } else {
      const f = c.hand.find(t => t.uid === a.card)
      if (!f?.id || a.kind !== 'play' || (a.clickCost ?? 1) !== 1) return false
      const hint = cardHints[f.id]
      c.hand = c.hand.filter(t => t !== f)
      if (cards[f.id].type === 'ice' && a.server) {
        const s = servers.find(t => t.id === a.server) ?? defaultServer
        c.credits -= s.ice.length
        const site = { ...s, ice: s.ice.concat(f) }
        servers = s === defaultServer ? [...servers, site] : servers.map(t => t === s ? site : t)
      } else if (hint?.refill?.credits && !hint.refill.draw && !cardHints[c.identity.id!]?.drawsOnIncome) {
        c.credits += hint.refill.credits - (a.creditCost ?? 0)
        c.discard = [...c.discard, f]
      } else return false
    }
    v = { ...v, servers, corp: c }
    const next = context(v, 'hard', x.m, x.opponent!.list)
    const policy = corpPolicy(next)
    a = credit
    let score = policy(credit).score
    for (const { action } of picks) {
      if (action.kind !== 'play' || cardHints[action.id!]?.firstAction ||
          (action.creditCost ?? 0) > c.credits || (action.clickCost ?? 1) > c.clicks) continue
      const f = c.hand.find(t => t.uid === action.card)
      if (!f) continue
      const value = policy(action, f).score
      if (value > score) { a = action; score = value }
    }
    if (c.hand.length < c.handSize && policy(draw.action).score > score) return true
  }
  return false
}

// Reorder independent actions before committing to a target. Actual
// wins, funded scoring lines and time-sensitive runs keep their clicks.
export function drawFirst(x: Context, best: Pick, picks: Pick[]): Pick {
  if (!x.opponent?.list || best.prize || best.install) return best
  const { v } = x, p = v[v.side], a = best.action, id = a.id ?? ''
  const hint = cardHints[id], runner = v.side === 'runner'
  if (p.clicks < 2 || best.score >= 12 || growth(x, best) > 0) return best
  // A draw can be poor in isolation at the hand limit yet be the
  // first step of a play that would otherwise leave too few cards.
  const draw = picks.find(t => t.action.kind === 'draw')
  const room = p.handSize - p.hand.length
  if (a.kind === 'play' && hint?.refill?.loseClick && p.clicks === 2) {
    const extra = room > 0 && !hint.refill.draw && draw ? draw : picks.find(t => t.action.kind === 'credit')
    if (extra) return { ...extra, score: best.score, reason: 'Save the event for the last click to avoid losing an action.' }
  }
  if (!draw || draw.score <= -100 || !p.deck || room < (runner ? 0 : -1) ||
      !['credit', 'run', 'play', 'remove-tag'].includes(a.kind)) return best
  if ((a.clickCost ?? 1) >= p.clicks || hint?.firstAction || hint?.extraBasicDraw) return best
  if (runner) {
    if (freeRefill(x)) return best
    if (a.kind === 'run' || cards[id]?.subtypes.includes('run')) {
      if (successDraw(x) || hint?.skipsCentralAccess || best.score >= 7 ||
          (a.server && remote(x.server(a.server)!) && p.clicks < 3)) return best
      if (Object.keys(x.opponent.list).some(id => cards[id].type === 'agenda' && x.opponent!.possible(id) &&
          (cardHints[id]?.stealCost?.clicks ?? 0) >= p.clicks - 1 && p.points + stealValue(id) >= p.goal)) return best
    }
    if (hint?.allCentrals || hint?.findBreaker || hint?.refill?.loseClick || hint?.possibleDraw ||
        (hint?.firstSuccessDraw && !x.m.success) ||
        hint?.powerIncome || hint?.extraClicks || hint?.clickDraw || hint?.economyAction?.draw) return best
    if (!room && (successDraw(x) || p.deck < p.handSize || (coreCost(id) &&
        cardHints[p.identity.id!]?.firstCore && !p.identity.turnLimits?.[0]?.used))) return best
    if (classes[id] && v.servers.some(s => s.ice.some(f => f.rezzed && supports(id, f) &&
        !x.breakers.some(b => supports(b.id!, f))))) return best
    if (p.tags && clicksToClear(p.tags, p.credits) >= p.clicks && (hint?.refill?.credits || a.kind === 'remove-tag')) return best
    if (x.m.success && !canRecover(x, p.hand.length + 1, p.credits, p.clicks - 1, p.deck - 1)) return best
  } else {
    if (p.deck <= 6 || cards[id]?.type === 'agenda' || x.roots.some(isAgenda) || hint?.recycleArchives ||
        (hint?.refill?.credits && cardHints[p.identity.id!]?.drawsOnIncome && !p.identity.turnLimits?.[0]?.used) ||
        (cards[id]?.type === 'operation' && !hint?.refill?.credits) ||
        isAgenda({ uid: '', id: x.rd?.[0] })) return best
    const agendas = p.hand.filter(isAgenda).length
    if (agendas >= 2 && (room <= 0 || a.kind !== 'play')) return best
    if ((v.runner.tags && p.clicks === 2) || v.actions.some(t =>
        t.kind === 'play' && cardHints[t.id!]?.optional?.kind === 'terminalTags')) return best
    const site = x.server(a.server)
    // Ice followed by the agenda fills both clicks. A new remote
    // doesn't have a server record until the first install resolves.
    if (agendas && p.clicks === 2 && cards[id]?.type === 'ice' &&
        (a.server === 'new' || (site && remote(site)))) return best
    if (site && !remote(site) && (alternateAccesses(v, site) || x.strategy.breach(site)?.win)) return best
  }
  // Spending the last cover cards leaves a refill to do later even if
  // there are enough distinct plays. Move that draw up and re-plan.
  const floor = runner ? Math.min(p.handSize, Math.max(2, scoreExposure(x).clean)) :
    p.hand.some(isAgenda) ? 3 : 0
  const refill = a.kind === 'play' && p.hand.length - 1 - coreCost(id) < floor
  // With enough cover for a blind encounter, don't postpone a
  // useful play merely to fill the last slot in grip.
  if (runner && !refill && p.hand.length >= Math.max(3, floor)) return best
  const after = committed(x, picks, best)
  // The mandatory draw can put HQ over its limit. It is still safe to
  // draw first if two independent plays will make room before discard.
  if (room + after.played <= 0 || (!room && runner && a.kind !== 'play')) return best
  const fund = !runner && p.credits < 4 && !hint?.refill?.credits && p.hand.length >= 3
  if (fund || (!refill && (draw.score < 0 || after.slots >= p.clicks))) {
    if (runner || !expectsDraw(x, best, picks, draw)) return best
  }
  // Use the best available refill that preserves the proposed payment.
  let choice = draw, gain = growth(x, draw)
  for (const t of picks) {
    const n = growth(x, t)
    if (n <= gain || t.score <= 0 || (t.action.clickCost ?? 1) > 1 ||
        (t.action.creditCost ?? 0) + (a.creditCost ?? 0) > p.credits) continue
    choice = t
    gain = n
  }
  return { ...choice, score: best.score, reason: 'Draw before committing the remaining clicks to a plan.' }
}
