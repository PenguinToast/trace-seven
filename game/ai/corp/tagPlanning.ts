import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { canEndRun, iceFee } from '../encounters.ts'
import { meatBonus, meatShield } from '../historicalDamage.ts'
import { replacementScore } from '../trace.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { lethalTagDamage, tagDamage } from './tactics.ts'
import { defaultServer, scoringBlocked, scoringPoints } from './scoring.ts'

const astro = 'astroscript_pilot_program'
const san = 'sansan_city_grid'
const fast = 'Install, advance and score in one turn.'
const finish = 'Use this accelerator to finish the agenda before the Runner has another turn.'
const bank = 'Bank the credits and keep the agenda in HQ for a score next turn.'
const tag = 'A tag can enable a follow-up attack on the Runner or their rig.'

type Menu = Map<Action, Plan>
const menus = new WeakMap<Context, Menu>()

// The ordinary scoring search prices one accelerator. Here a repeatable
// discount, saved counters and one Psychographics can combine on the
// same server. Commit only the first action, then price the new menu.
function prepare(x: Context) {
  const { v } = x, { corp: c, runner: r, actions } = v
  const results: Menu = new Map()
  function offer(a: Action | undefined, score: number, reason: string) {
    if (a && score > (results.get(a)?.score ?? -Infinity)) results.set(a, plan(score, reason))
  }
  const find = (kind: string, f: Face, s?: Server) =>
    actions.find(a => a.kind === kind && a.card === f.uid && (!s || a.server === s.id))
  const play = (id: string) => actions.find(a => a.kind === 'play' && a.id === id && !a.server && !a.secondary)
  const tags = r.tags ?? 0
  const drain = c.hand.some(f => f.id === 'closed_accounts') && r.credits >= 4
  const psycho = c.hand.find(f => f.id === 'psychographics')
  const ravens = actions.filter(a => a.kind === 'ability' && a.id === 'data_raven')
  const power = ravens.reduce((n, a) => n + counters(x.face(a.card), 'power'), 0)
  if (power && c.clicks) {
    const tagged = { ...x, v: { ...v, runner: { ...r, tags: tags + power } } }
    if (c.hand.some(t => tagDamage(t.id!, tags + power) &&
        (lethalTagDamage(tagged, t, 'now') || lethalTagDamage(tagged, t, 'fund'))))
      offer(ravens[0], 77, tag)
  }
  if ((power || tags) && c.scored.some(f => f.id === 'private_security_force' && !f.suppressed) &&
      (1 + meatBonus(v)) * c.clicks > r.hand.length + meatShield(v)) {
    const fire = actions.find(a => a.kind === 'ability' && a.id === 'private_security_force')
    offer(tags ? fire : ravens[0], 78, 'Exploit a window to deal damage before the Runner can recover.')
  }
  if (drain && c.clicks && c.credits && !tags && power) offer(ravens[0], 17, tag)
  if (drain && tags) offer(play('closed_accounts'), 18, 'Drain the tagged Runner’s credits.')
  const credit = actions.find(a => a.kind === 'credit')
  const lethalBoom = has(c.hand, 'boom') && r.hand.length + meatShield(v) < 7 + meatBonus(v)
  const newsCycle = c.scored.length >= 2 && has(c.scored, 'breaking_news') && play('24_7_news_cycle')
  if (newsCycle && lethalBoom) {
    // Forfeiting is irreversible. Replaying Breaking News gives two
    // temporary tags, so both clicks for the double must remain.
    if (tags + power < 2 && c.clicks >= 3 && c.credits >= 4) offer(newsCycle, 78, tag)
    else for (const a of actions) if (a.kind === 'play' && a.id === newsCycle.id) results.set(a, skip)
  }
  if (lethalBoom && (tags + power >= 2 || newsCycle) && c.credits < 4) {
    const sweeps = r.hand.length >= 3 && play('sweeps_week')
    offer(sweeps || credit, 24, 'Prepare enough damage to flatline the Runner on a tagged turn.')
  }
  const replacements = psycho && play('midseason_replacements')
  if (replacements) {
    const score = replacementScore(x, replacements.creditCost ?? 5)
    if (score) offer(replacements, c.points + score.points >= c.goal ? 46 : 29 + score.points, tag)
  }

  const countersOn = c.scored.filter(f => f.id === astro && !f.suppressed && counters(f, 'agenda'))
  const stock = countersOn.reduce((n, f) => n + counters(f, 'agenda'), 0)
  const inHQ = c.hand.find(f => f.id === san)
  const gridRooms = v.servers.filter(s => remote(s) && has(s.root, san))
  const deployed = x.roots.find(isAgenda)
  if (!(stock || inHQ || gridRooms.length || psycho && (tags || power))) return results
  const income = play('hedge_fund') ?? credit
  const lift = income?.id === 'hedge_fund' ? 4 : 1
  const candidates = deployed ? [deployed] : c.hand.filter(isAgenda)
  for (const agenda of candidates) {
    const install = !deployed
    if (left(agenda) <= 0 || scoringBlocked(x, agenda, install)) continue
    const wins = c.points + scoringPoints(x, agenda) >= c.goal
    const news = agenda.id === 'breaking_news' && !wins
    const rooms = install ? [defaultServer, ...gridRooms] : v.servers.filter(s => s.root.includes(agenda))
    for (const room of rooms) {
      if (install && room.root.some(f => spec(f).type !== 'upgrade')) continue
      const grid = room.root.find(f => f.id === san && !f.suppressed)
      const here = grid?.rezzed ? [true] : grid ? [false, true] : [false]
      for (const useGrid of here) {
        const rez = useGrid && grid && !grid.rezzed ? grid : undefined
        const fee = rez ? (find('rez', rez)?.creditCost ?? spec(rez).cost ?? 0) : 0
        // The projected requirement already includes a live modifier
        // when the agenda is installed. In HQ it has no server.
        const need = left(agenda) - Number(useGrid && (install || !!rez))
        for (let tokens = 0; tokens <= Math.min(stock, need); tokens++) {
          const steps = need - tokens
          const money = fee + steps
          const boosts = psycho && steps >= 2 && tags + power >= 2 ? [0, Math.min(steps, tags + power)] : [0]
          for (const boost of boosts) {
            const clicks = Number(install) + steps - Math.max(0, boost - 1)
            const fund = Math.max(0, money - c.credits)
            const fundClicks = fund ? 1 + Math.max(0, fund - lift) : 0
            const spare = c.clicks - clicks - fundClicks
            const after = c.credits + (fund ? lift + fundClicks - 1 : 0) - money
            const kill = news && lethalBoom && spare >= 2 && after >= 4 && tags < 2
            const payoff = kill || news && drain && !tags && spare >= 1 && after > 0
            // Leave simple lines to the ordinary scorer. Reserve the
            // last agenda counter unless it actually buys a score or
            // frees a click for a meaningful tag punishment.
            if (!useGrid && !tokens && !boost) continue
            if (spare >= 0) {
              const extra = boost && agenda.id === 'project_beale'
                ? Math.max(0, Math.floor((counters(agenda) + tokens + Math.min(c.credits - fee, tags) - 3) / 2)) : 0
              if (!extra && !payoff && (rez || tokens || boost) && c.clicks >= Number(install) + left(agenda) &&
                  c.credits >= left(agenda)) continue
              if (tokens && !payoff && !wins && spare >= 1 && money < c.credits) continue
              const points = scoringPoints(x, agenda) + extra
              const score = (kill ? 45 : c.points + points >= c.goal ? 48 : 30) + points +
                (agenda.id === astro ? 1.5 : 0) + (payoff ? 1 : 0) -
                tokens * 0.65 - Number(!!boost) * 0.35 - Number(!!rez) * 0.4
              const next = fund ? income : install ? find('play', agenda, room)
                : rez ? find('rez', rez) : tokens ? find('ability', countersOn[0])
                : boost > tags ? ravens[0] : boost ? play('psychographics') : find('advance', agenda)
              offer(next, score, fund ? bank : install ? fast : finish)
            } else if (install && clicks <= 3 && fund && fundClicks <= c.clicks && c.deck && boost <= power) {
              // The Runner can clear tags. Only count stored counters
              // and a funded grid in the overnight projection.
              offer(income, wins ? 16 : 10.2, bank)
            }
          }
        }
      }
    }
    // Stage a new grid only for a known next-turn score. AstroScript
    // can then supply a second discount to a larger agenda on turn 3.
    const chain = agenda.id === astro && c.hand.some(t => t !== agenda && isAgenda(t) && left(t) === 4)
    if (chain && c.deck >= 2 && (gridRooms.length || inHQ) && !stock &&
        c.credits < 4 + (gridRooms.some(s => s.root.some(t => t.id === san && t.rezzed)) ? 0 : 6))
      offer(income, 12.5, bank)
    if (install && c.deck && inHQ && !gridRooms.length && left(agenda) - stock === 3) {
      const required = (spec(inHQ).cost ?? 0) + 2
      if (c.credits < required) {
        offer(income, 8.6, bank)
      } else {
        for (const s of [defaultServer, ...v.servers.filter(remote)]) {
          if (s.root.some(t => spec(t).type !== 'upgrade' || spec(t).subtypes.includes('region'))) continue
          offer(find('play', inHQ, s), (chain || wins ? 14 : 11) + Math.min(3, s.ice.length) * 0.2,
            'Keep a way to score without leaving the agenda vulnerable.')
        }
      }
    }
  }
  return results
}

// The grid, AstroScript and Psychographics let agendas wait in HQ.
// If the bank supports expensive ice, prevent repeat central steals
// while building those lines. A tag alone does not stop the run.
const tracing = (f: Face) => f.id === 'hunter' || f.id === 'matrix_analyzer' || f.id === 'data_raven'
const blocking = (f: Face) => !!f.id && canEndRun(f.id)
const scoringRoom = (s: Server) => remote(s) && !s.root.some(t => spec(t)?.type === 'asset')

function protectFastAdvance(x: Context, a: Action, f?: Face) {
  const { v } = x, { decklist, corp: c, runner: r } = v
  if (!f || !decklist?.psychographics || !decklist[astro] || !decklist.melange_mining_corp || !decklist.tollbooth) return
  if (v.run) {
    if (a.kind !== 'rez' || !tracing(f)) return
    if ((r.tags ?? 0) >= 3) return skip
    // Keep an inner stop funded. A diversion to a central can also
    // strand the ice protecting the agenda we just installed.
    const needs = v.servers.filter(s => s.id === v.run?.server || s.root.some(isAgenda))
    const reserve = Math.max(0, ...needs.flatMap(s => s.ice.filter(t => !t.rezzed && blocking(t))
      .map(t => iceFee(x, t, s))))
    if (c.credits >= reserve && c.credits - (a.creditCost ?? iceFee(x, f)) < reserve) return skip
    return
  }
  // Mine below the cost of Tollbooth plus a turn of advances.
  if (f.id === 'melange_mining_corp' && (a.kind === 'rez' || a.kind === 'ability') &&
      c.clicks >= 3 && c.credits < 11 && !x.roots.some(isAgenda))
    return plan(12, 'Use this card to get more out of each click.')
  if (a.kind !== 'play') return
  if (f.id === 'hedge_fund' && c.credits < 12)
    return plan(20, 'Use this operation to fund ice and advancements.')
  if (a.server === 'new' && (f.id === 'pad_campaign' || f.id === 'melange_mining_corp' && !has(x.roots, f.id)))
    return plan(9, 'An economy asset turns this remote into a source of credits.')
  if (f.id === 'sea_source' && !c.hand.some(t => tagDamage(t.id!, 2)) && (r.tags ||
      !has(c.hand, 'closed_accounts') || c.credits < r.credits + 3)) return skip
  const s = x.server(a.server)
  if (a.server && tracing(f) && ((r.tags ?? 0) >= 2 || s?.ice.some(tracing) ||
      s?.ice.length && f.id !== 'data_raven')) return skip
  if (f.id === 'breaking_news' && c.points + 1 < c.goal && !x.server('rd')?.ice.length &&
      c.hand.some(t => spec(t).type === 'ice')) return skip
  // Open one scoring lane when the larger agendas cannot fast advance.
  // A threatened central gets first call on the same ice and credits.
  if (a.server && blocking(f) && (a.server === 'new' || s && scoringRoom(s)) &&
      c.hand.some(t => isAgenda(t) && left(t) >= 3) && c.credits + c.clicks >= iceFee(x, f, s) + 2 &&
      !v.servers.some(room => scoringRoom(room) && room.ice.some(blocking)))
    return plan(12 + Number(f.id === 'tollbooth') + Number(!!s?.ice.length),
      'Protect a remote before installing an agenda. Keep credits available to rez this ice.')
  if (!s || (s.id !== 'rd' && s.id !== 'hq')) return
  const flood = c.hand.filter(isAgenda).length
  if (s.id === 'hq' && flood < 2) return
  if (blocking(f) && !s.ice.some(blocking) && c.credits + c.clicks - 1 >= s.ice.length + iceFee(x, f, s))
    return plan(16 + Number(f.id === 'tollbooth') + Number(s.id === 'hq' && (x.strategy.multiHQ || flood >= 3)),
      s.id === 'rd' ? 'Force the Runner to deal with ice before seeing your next draw.'
        : 'Protect agendas in HQ from repeated random accesses.')
  if (f.id === 'red_herrings' && !has(s.root, f.id))
    return plan(s.id === 'hq' ? 10 : 9, 'Keep agendas out of vulnerable servers and Archives.')
}

export function tagPlanning(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, c = v.corp
  if (x.easy) return
  if (v.run) return protectFastAdvance(x, a, f)
  if (v.active !== 'corp') return
  if (a.discardCount && (f?.id === 'boom' || f?.id === '24_7_news_cycle') &&
      has(c.hand, 'boom') && has(c.scored, 'breaking_news') && c.hand.filter(t => t.id === f.id).length === 1)
    return plan(5, 'Keep enough damage for the next turn with two tags.')
  if (a.discardCount && f && !x.roots.some(isAgenda) && c.hand.some(isAgenda) &&
      (f.id === 'psychographics' && (v.runner.tags ?? 0) >= 2 || f.id === san && !has(x.roots, san)) &&
      c.hand.filter(t => t.id === f.id).length === 1)
    return plan(5, 'Keep the tool that makes the next score possible.')
  if (v.phase !== 'action') return
  let menu = menus.get(x)
  if (!menu) {
    menu = prepare(x)
    menus.set(x, menu)
  }
  const line = menu.get(a) ?? protectFastAdvance(x, a, f)
  if (line) return line
  if (v.decklist?.psychographics && v.decklist?.[astro]) {
    if (a.kind === 'play' && f?.id === san && !x.server(a.server)?.ice.length) return skip
    if (a.kind === 'play' && f?.id === 'ghost_branch' && !has(c.hand, 'trick_of_light') &&
        !has(c.hand, 'mushin_no_shin') && !x.m.corpStyle?.swarm) return skip
    // The opening HQ needs cover and the large agendas need income.
    // Scoring one point on turn one leaves both centrals open and no
    // click to exploit the temporary tags.
    if (a.kind === 'play' && f?.id === 'breaking_news' && v.turn === 1 &&
        c.hand.some(t => spec(t).type === 'ice') && !v.servers.some(s => s.ice.length)) return skip
  }
  // Spending a large lead in tags needs both halves of the combo.
  // Dig only with room, enough cash and a confirmed remaining target.
  const tip = a.kind === 'play' && f?.id === 'anonymous_tip'
  if ((tip || a.kind === 'draw') && (v.runner.tags ?? 0) >= 3 && c.deck > 8 && c.credits >= 4 &&
      c.hand.length + Number(tip) < c.handSize && !x.roots.some(isAgenda) && v.decklist?.psychographics) {
    const pool = remainingDeck(v)
    const holds = has(c.hand, 'psychographics')
    if (pool && (holds && !c.hand.some(isAgenda) || !holds && pool.psychographics && c.hand.some(isAgenda)))
      return plan(tip ? 9 : 6.6, 'Look for the next agenda or another way to protect it.')
  }
}
