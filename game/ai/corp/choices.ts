import { cards } from '../../catalog.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceThreat, protection, trap } from './defense.ts'
import { corpInstall, defaultServer } from './install.ts'
import { acceleration, canFlatlineWithMindscaping } from './tactics.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'

type Choice = { prompt: string; label: string; source?: string; face?: Face }

const damage = 'Take the damage line when it can exhaust the Runner’s grip.'
const funds = 'Preserve the credits that let you score or defend the next run.'
const protect = 'Keep agendas out of exposed servers and Archives.'

// A single prompt can include cards, servers, amounts and a decline.
// Apply the more specific card/phase rules before the shared fallbacks.
export function corpChoice(x: Context, a: Action, f?: Face): Plan | undefined {
  if (f?.selected) return skip
  const choice = {
    prompt: (x.v.prompt ?? '').toLowerCase(),
    label: a.label.toLowerCase(),
    source: x.v.focus?.id,
    face: f,
  }
  if (x.hard && choice.source === 'retribution' && f?.id && spec(f).side === 'runner')
    return retributionTarget(x, f)
  if (a.kind === 'discard' && f?.id && x.m.corpStyle?.fast)
    return plan(20 - keep(x, f), 'Keep scoring tools and agendas.')
  return (
    boardChoice(x, a, choice) ??
    handChoice(x, choice) ??
    effectMode(x, choice) ??
    paymentOrBid(x, choice) ??
    trashOrDecline(x, a, choice)
  )
}

function keep(x: Context, t: Face) {
  const id = t.id ?? ''
  if (isAgenda(t)) return 20
  if (id === 'flood_the_market') return 10
  if (spec(t).unique && has(x.roots, id)) return 0
  if (['end_of_the_line', 'oppo_research', 'nanomanagement', 'the_holo_man'].includes(id)) return 8
  if (/gain \d+\[credit\]/i.test(spec(t).text)) return 6
  if (id === 'spin_doctor') return 7
  return spec(t).type === 'ice' ? 4 : 2
}

function retributionTarget(x: Context, f: Face): Plan {
  const { v } = x
  const c = v.corp
  // Compare the public rig before and after losing this particular
  // breaker. A second copy or an alternate breaker can keep a route open.
  const without = { ...x, breakers: x.breakers.filter((b) => b.uid !== f.uid) }
  let value = f.id === 'conduit' ? 8 : f.id === 'docklands_pass' ? 4 : (spec(f).cost ?? 0) / 3
  if (without.breakers.length < x.breakers.length) {
    for (const server of v.servers) {
      const before = Math.min(10, protection(x, server, c.credits + 2))
      const after = Math.min(10, protection(without, server, c.credits + 2))
      value += (after - before) * (remote(server) ? 2 : 1)
    }
  }
  return plan(value, 'Close a route through your ice or deny repeated extra accesses.')
}

function boardChoice(x: Context, a: Action, { prompt, label, source, face: f }: Choice) {
  const { v, m } = x
  if (f?.id && /play (an?|1) operation/i.test(prompt)) {
    if (f.id === 'flood_the_market') return x.roots.some(isAgenda) ? plan(20, acceleration) : skip
    return plan(keep(x, f), 'Use the free operation while it is available.')
  }
  const s = x.server(a.server ?? a.label) ?? (label === 'new remote' ? defaultServer : undefined)
  if (s && (/where should .*installed/.test(prompt) || prompt === 'choose a server') && v.focus?.id) {
    const pick = corpInstall(x, s, v.focus)
    // If the effect forced an otherwise undesirable agenda install, pick
    // the safest offered destination. Don't overwrite another agenda.
    if (isAgenda(v.focus) && pick.score < 0 && !s.root.some(isAgenda))
      return plan(
        -50 + Math.min(25, protection(x, s, v.corp.credits)) + (has(s.root, 'the_holo_man') ? 12 : 0),
        protect,
      )
    return pick
  }
  if (s && prompt.startsWith('move ')) {
    if (source === 'the_holo_man' && (s.root.some(isAgenda) || (remote(s) && s.ice.length && !s.root.length)))
      return plan(10, 'Move the upgrade to your scoring server.')
    return skip
  }
  if (
    f?.id &&
    /install/.test(prompt) &&
    !/trash|uninstall/.test(prompt) &&
    spec(f).side === 'corp' &&
    !x.roots.includes(f) &&
    ['ice', 'asset', 'agenda', 'upgrade'].includes(spec(f).type)
  ) {
    if (/other remote/.test(prompt)) {
      if (isAgenda(f)) return skip
      const recent = m.install === 'new' ? v.servers.at(-1)?.id : m.install
      const other = v.servers.find((t) => remote(t) && t.id !== recent) ?? defaultServer
      if (spec(f).type === 'ice')
        return plan(7 + iceThreat(x, f, other) * 0.2, 'Use this free install to protect a second remote.')
      if (spec(f).type === 'asset' && other.root.some((t) => spec(t).type !== 'upgrade')) return skip
      if (!has(other.root, f.id)) return plan(5, 'Build the second remote without a click.')
      return skip
    }
    if (isAgenda(f) && source === 'warm_reception') return skip
    const locations = [...v.servers, defaultServer].filter(
      (t) => remote(t) || !['asset', 'agenda'].includes(spec(f).type),
    )
    return locations.reduce((best, t) => {
      const play = corpInstall(x, t, f)
      return play.score > best.score ? play : best
    }, skip)
  }
  if (f?.id && (/(place|move).*advance|move counters/.test(prompt) || source === 'seamless_launch')) {
    return isAgenda(f) && left(f) > 0
      ? plan(22, 'Complete your scoring requirement first.')
      : plan(
          spec(f).side !== 'corp' || isAgenda(f) ? -1 : f.id === 'pharos' || trap(f) ? 3 : 1,
          'Advance a card that can use the counters.',
        )
  }
}

function handChoice(x: Context, { prompt, label, source, face: f }: Choice) {
  const { v } = x
  const c = v.corp
  if (source === 'federal_fundraising' && /^position/.test(prompt) && f?.id) {
    const weight =
      f.id === 'the_holo_man' && !has(x.roots, f.id)
        ? 28
        : f.id === 'working_prototype'
        ? 25
        : f.id === 'stoke_the_embers' && counters(c.identity, 'power')
        ? 0
        : isAgenda(f)
        ? 15
        : keep(x, f)
    return plan(weight, 'Order the top of R&D for a fast score.')
  }
  if (source === 'warm_reception' && /derez/.test(prompt) && f) return skip
  if (source === 'balanced_coverage' && /predict/.test(prompt)) {
    const known = [
      ...x.roots,
      ...v.servers.flatMap((t) => t.ice),
      ...c.hand,
      ...c.discard,
      ...c.scored,
      ...v.runner.scored,
    ]
    const count = Object.entries(v.decklist ?? {}).reduce(
      (total, [id, n]) => total + (cards[id]?.type === label ? n : 0),
      0,
    )
    return plan(
      count - known.filter((t) => spec(t)?.type === label).length,
      'Predict the most common type still in R&D.',
    )
  }
  if (source === 'moon_pool' && f && /hq|shuffle/.test(prompt))
    return plan(isAgenda(f) ? 16 : -2, 'Recycling agendas gives immediate advancement counters.')
  if (f?.id && prompt === 'shuffle a card into r&d' && c.hand.includes(f)) return skip
  if (f?.id && prompt.includes('archives to hq')) {
    const priority = f.id === 'flood_the_market' && !has(c.hand, 'flood_the_market') ? 27 : keep(x, f)
    return plan(priority, 'Retrieve the card most useful for your next score.')
  }
  if (/shuffle.*archives|shuffle.*hq/.test(prompt) && f?.id) {
    if (isAgenda(f)) return plan(20, protect)
    if (/archives/.test(prompt)) return plan(keep(x, f), funds)
    return plan(12 - keep(x, f), funds)
  }
  if (source === 'cohort_guidance_program' && /trash from hq/.test(prompt) && f?.id) {
    if (c.discard.includes(f))
      return plan(x.roots.some(isAgenda) ? 22 : 0, 'Use a card in Archives for a free advancement.')
    return plan(isAgenda(f) ? -1 : 16 - keep(x, f), funds)
  }
  if (f?.id && /trash 1 and add|put on top of r&d/.test(prompt)) return plan(19 - keep(x, f), protect)
}

function effectMode(x: Context, { source, label }: Choice) {
  const { v } = x
  const c = v.corp
  if (source === 'mindscaping' && /net damage|gain 4/.test(label))
    return plan(canFlatlineWithMindscaping(x, true) === label.includes('damage') ? 12 : 0, damage)
  if (/end (this|the) run/.test(label) && v.run && v.focus?.id !== 'bran_1_0')
    return plan(14, 'Stop the Runner before access.')
  if (source === 'fully_operational' || source === 'red_level_clearance' || source === 'nbn_reality_plus') {
    if (/gain .*click/.test(label)) return plan(13, 'Recover the click first.')
    const draw = c.deck >= 5 && c.hand.length <= c.handSize - 2 && c.credits >= 6
    return plan((draw ? /draw/ : /credit/).test(label) ? 10 : 1, funds)
  }
  if (source === 'predictive_planogram') {
    // Leave enough cards for compulsory draws after taking three.
    if (x.hard && c.deck < 5)
      return plan(label.startsWith('gain') ? 8 : 0, 'Take credits to keep R&D from running out.')
    if (label.startsWith('both')) return plan(12, 'Take both benefits while the Runner is tagged.')
    const draw = x.hard && c.credits >= 7 && c.hand.length <= c.handSize - 2
    return plan(
      label.startsWith('draw') === draw ? 8 : 1,
      draw ? 'Refill HQ to find defenses and make agendas harder to steal.' : funds,
    )
  }
  if (source === 'bigger_picture') return plan(/remove/.test(label) && v.runner.credits >= 4 ? 9 : 3, funds)
}

function paymentOrBid(x: Context, { label, source, prompt }: Choice) {
  if (!/^\d+$/.test(label)) return
  const numeric = Number(label)
  const { v } = x
  const c = v.corp
  if (/remove how many tags/.test(prompt)) return plan(Math.min(numeric, Math.ceil(v.runner.credits / 5)), funds)
  if (/pay x credits and remove x tags/.test(prompt))
    return plan(
      v.runner.scored.some((t) => spec(t)?.points === numeric) ? numeric + 3 : -1,
      'Recover a stolen agenda.',
    )
  if (source === 'phat_gioan_baotixita' || source === 'reduced_service') return plan(numeric + 2, damage)
  if (/psi bid/.test(prompt)) {
    const n = x.v.actions.length
    // Vary the bid using observations, never the opposing secret choice.
    return plan(
      numeric === (c.credits + v.turn + c.hand.length) % Math.max(n, 1) ? 4 : 1,
      'Keep your secret bid hard to predict.',
    )
  }
}

function trashOrDecline(x: Context, a: Action, { prompt, source, face: f }: Choice) {
  const { v } = x
  const c = v.corp
  if (source === 'anoetic_void' && a.answer) {
    const attacked = x.server(v.run?.server)
    const agenda = attacked?.root.find(isAgenda)
    if (agenda) {
      // Don't give away agendas in Archives to deny a single access
      // unless the score or steal here can decide the match.
      const points = spec(agenda).points ?? 0
      if (
        x.hard && c.hand.filter((card) => !isAgenda(card)).length < 2 &&
        c.points + points < c.goal && v.runner.points + points < v.runner.goal
      )
        return skip
      return plan(15, protect)
    }
    // Don't spend the reserve for the next score just to save an upgrade.
    if (
      x.hard &&
      attacked &&
      remote(attacked) &&
      (c.hand.filter((card) => !isAgenda(card)).length < 4 || c.credits < 6)
    )
      return skip
    return plan(1, protect)
  }
  if (x.hard && source === 'longevity_serum' && prompt.includes('trash') && f?.id) {
    // Only three cards can return from Archives. Keep a scoring target,
    // bury surplus agendas and leave the defenses in hand.
    if (isAgenda(f) && c.hand.filter(isAgenda).length > 1 && c.discard.filter(isAgenda).length < 3)
      return plan(6 - (spec(f).points ?? 0), protect)
    return skip
  }
  if (prompt.includes('forfeit') && a.answer) return skip
  if (
    f?.id &&
    spec(f).side === 'corp' &&
    /trash/.test(prompt) &&
    !/trash an existing/.test(prompt) &&
    !['hansei_review', 'moon_pool'].includes(source ?? '')
  )
    return plan(16 - keep(x, f), protect)
  if (c.deck <= 2 && a.answer && (source === 'superconducting_hub' || /draw|top 3/.test(prompt))) return skip
  if (
    source === 'clearinghouse' &&
    a.answer &&
    counters(v.focus) <= v.runner.hand.length &&
    counters(v.focus) < 4
  )
    return skip
}
