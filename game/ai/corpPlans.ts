import { cards } from '../catalog.ts'
import { goal } from '../story/setup.ts'
import type { Face, Server } from '../types.ts'
import type { Context } from './context.ts'
import { price } from './encounters.ts'
import { defendedCentral } from './mission.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from './shared.ts'

export const defaultServer: Server = { id: 'new', label: 'New remote', root: [], ice: [] }

export const tags = (x: Context) => x.v.runner.tags ?? 0
export const recycle = (x: Context) => x.v.corp.discard.some(isAgenda)
const tagDamage = (x: Context) => Math.min(3, tags(x))
const canFollow = (x: Context, id: string, credits: number, clicks: number) =>
  has(x.v.corp.hand, id) && credits >= (cards[id].cost ?? 0) && clicks >= 1
export function mindDamage(x: Context, paid: boolean) {
  const c = x.v.corp
  return (
    !!tags(x) &&
    (tagDamage(x) > x.v.runner.hand.length ||
      (canFollow(x, 'end_of_the_line', c.credits - (paid ? 0 : 2), c.clicks - (paid ? 0 : 1)) &&
        tagDamage(x) + 4 > x.v.runner.hand.length))
  )
}

// Judge the *passage*, not the printed rez cost. In particular, a tax
// that can be taken as damage is not a wall against a full grip.
export function iceThreat(x: Context, f: Face, s: Server) {
  const r = x.v.runner
  const cost = price(x, f, s)
  const threat = Math.min(9, cost)
  switch (f.id) {
    case 'tithe':
      return 0.6
    case 'diviner':
      return Math.min(threat, 1.9)
    case 'karuna':
      return Math.min(threat, r.hand.length >= 4 ? 3 : 5)
    case 'bran_1_0':
      return Math.min(threat, 4.5)
    case 'funhouse':
      return Math.min(threat + 1.3, 2.3)
    case 'whitespace':
      return r.credits >= 7 ? Math.min(threat, 2.6) : threat
    case 'n_pot': {
      // Even without a decoder the Runner can pay 3 per live subroutine.
      const level = Math.max(x.v.corp.points, r.points)
      return Math.min(threat, level >= 4 ? 9 : level >= 2 ? 6 : 3)
    }
    case 'ping':
      return threat + (!f.rezzed ? 0.6 : 0)
    case 'sandstone':
      return Math.max(1, threat - 0.75)
    case 'afshar':
      return s.id === 'hq' ? Math.max(3, threat) : threat
    case 'envelopment':
      return f.rezzed && !counters(f, 'power') ? 0 : threat
    default: {
      const { text, subtypes } = spec(f)
      if (subtypes.includes('bioroid')) return Math.min(threat, 3.5)
      if (/end the run unless/i.test(text)) return Math.min(threat, 3.3)
      if (/end the run/i.test(text)) return threat
      const stakes =
        /tag/i.test(text) && x.m.corpStyle?.punish
          ? 4.3
          : /damage/i.test(text)
            ? 3.1
            : /trash .*program/i.test(text)
              ? 2.7
              : 0.9
      return Math.min(threat, stakes)
    }
  }
}
// Pay for the defenses in the order the Runner encounters them. A
// rezzed layer costs nothing. A facedown upgrade still needs a budget.
export function barrier(x: Context, s: Server, budget: number) {
  let tax = 0,
    paid = 0,
    stop = false
  for (const ice of [...s.ice].reverse()) {
    const fee = ice.rezzed ? 0 : (spec(ice).cost ?? 0)
    if (budget - paid < fee) continue
    const value = iceThreat(x, ice, s)
    if (!value) continue
    paid += fee
    tax += value
    if (ice.id !== 'n_pot' && value >= 7 && !Number.isFinite(price(x, ice, s))) stop = true
  }
  const gate = s.root.find((f) => f.id === 'manegarm_skunkworks')
  if (gate && (gate.rezzed || budget - paid >= 2)) {
    if (!gate.rezzed) paid += 2
    tax += 3
  }
  for (const t of s.root) {
    const fee = t.rezzed ? 0 : (spec(t).cost ?? 0)
    if (budget - paid < fee) continue
    if (t.id === 'anoetic_void') {
      // Every stop buys another trip through the ice and costs the Runner
      // a click. They can still get through once credits or HQ run out.
      const cards = x.v.corp.hand.filter((card) => !isAgenda(card)).length
      const uses = Math.floor(Math.min(cards, budget - paid - fee) / 2)
      if (uses) {
        tax += (tax + 3) * uses
        paid += fee + 2 * uses
      }
    }
    if (t.id === 'reduced_service') {
      const toll = t.rezzed ? counters(t, 'power') : Math.min(4, budget - paid)
      tax += 2 * toll
      if (!t.rezzed) paid += toll
    }
    if (t.id === 'border_control' || t.id === 'daniela_jorge_inacio') {
      paid += fee
      tax += 2
    }
  }
  return { tax, paid, stop }
}
export const protection = (x: Context, s: Server, budget: number) => barrier(x, s, budget).tax
export const incomeOnAdvance = (x: Context) =>
  x.v.corp.identity.id === 'weyland_consortium_built_to_last' ? 2 : 0
export const bonusAdvance = (x: Context) => x.v.corp.hand.filter((f) => f.id === 'seamless_launch').length
// Search short scoring lines. A tool either places counters, gives extra
// clicks, or does both. Only known cards and current credits enter the
// calculation; an unknown draw never completes a line.
type Tool = { uid: string; clicks: number; cost: number; amount: number }
export const protectedRemotes = (x: Context) =>
  x.v.servers.filter((s) => remote(s) && s.root.length && s.ice.length).length
const onBoard = (x: Context) => x.v.servers.reduce((sum, s) => sum + s.root.length + s.ice.length, 0)
export function finishLine(x: Context, s: Server, f: Face, install: boolean): Tool | undefined {
  const { v, m } = x,
    c = v.corp
  const fromHQ = install && c.hand.some((t) => t.uid === f.uid)
  const reward = install && !fromHQ && f.id === 'stoke_the_embers' ? 1 : 0
  const bank = c.credits + reward * 2
  const needed = Math.max(0, left(f) - reward)
  const clicks = c.clicks - Number(install && v.phase !== 'choice')
  if (
    clicks < 0 ||
    m.cannotScore ||
    (f.id === 'vulnerability_audit' && (install || m.installedAgenda)) ||
    (f.id === 'azef_protocol' && onBoard(x) < (install ? 1 : 2))
  )
    return
  const refund = counters(f) === 0 ? incomeOnAdvance(x) : 0
  const basic = { uid: '', clicks: 0, cost: 0, amount: 0 }
  if (clicks >= needed && bank >= Math.max(needed ? 1 : 0, needed - refund)) return basic
  if (x.easy) return
  const plans: Tool[] = []
  for (const p of [...c.hand, ...x.roots]) {
    const id = p.id
    if (!id || m.usedTools?.includes(p.uid)) continue
    const installed = x.roots.includes(p)
    const here = s.root.includes(p)
    const add = (actions: number, amount: number, cost = 0) =>
      plans.push({ uid: p.uid, clicks: actions, amount, cost: cost + (p.rezzed ? 0 : (spec(p).cost ?? 0)) })
    if (id === 'nanomanagement') add(-1, 0)
    if (id === 'big_deal' && needed <= 4) add(1, 4)
    if (id === 'shipment_from_vladisibirsk' && (v.runner.tags ?? 0) >= 2) add(1, 4)
    if (id === 'flood_the_market')
      add(
        !c.playedDouble && x.roots.some((t) => t.id === 'synchrocyclotron' && t.rezzed) ? 1 : 2,
        protectedRemotes(x) + Number(install && s.ice.length > 0 && !s.root.length),
      )
    if (id === 'the_holo_man' && here) add(1, fromHQ || m.installedHQ ? 2 : 3, 4)
    if (id === 'vladisibirsk_city_grid' && here && counters(p) >= 2) add(0, 2)
    if (id === 'hype_machine' && here) add(0, 1)
    if (id === 'bass_ch1r180g4' && installed) add(-1, 0)
    if (id === 'moon_pool' && installed)
      add(0, Math.min(2, c.hand.filter((q) => q.uid !== f.uid && isAgenda(q)).length))
  }
  // A click-granting operation requires a click to start. Avoid paying for
  // an accelerator which cannot finish this turn.
  return plans
    .filter((t) => {
      const steps = Math.max(0, needed - t.amount)
      return (
        t.clicks + steps <= clicks &&
        (t.clicks >= 0 || clicks >= 1) &&
        bank >= t.cost + Math.max(steps ? 1 : 0, steps - (t.amount ? 0 : refund))
      )
    })
    .sort((a, b) => a.cost - b.cost)[0]
}

export const trap = (p: Face) => /when the Runner accesses|when the Runner steals/i.test(spec(p).text)
export const fresh = (x: Context, s: Server) =>
  remote(s) &&
  !s.ice.length &&
  s.root.length === 1 &&
  !s.root[0].rezzed &&
  !counters(s.root[0]) &&
  !!x.m.initialRoots &&
  !x.m.initialRoots.includes(s.root[0].uid)
// An old server might already have been checked. Only new, unadvanced
// facedown root cards count as interchangeable decoys.
export function cover(x: Context) {
  const { v, m } = x,
    c = v.corp,
    r = v.runner
  if (!x.hard || !m.corpStyle?.swarm || m.bluffFailed) return false
  if (m.disguised) return true
  // Prefer an imminent fast score or flatline to a coin flip. Against a
  // Runner checking multiple remotes, wait for pressure on their clicks.
  if (
    has(x.roots, 'the_holo_man') ||
    has(c.hand, 'the_holo_man') ||
    (m.corpStyle.lethal &&
      (has(c.hand, 'end_of_the_line') ||
        has(c.hand, 'oppo_research') ||
        has(x.roots, 'moon_pool') ||
        has(c.hand, 'moon_pool')))
  )
    return false
  const alert = v.log.filter((text) => /^Successful run on Server/.test(text)).length >= 2
  if (alert && r.hand.length >= 2 && !tags(x) && !has(c.scored, 'false_lead')) return false
  const other = c.hand.filter(
    (f) => spec(f).type === 'asset' && (!spec(f).unique || !has(x.roots, f.id!)),
  ).length
  return (
    v.servers.filter((s) => fresh(x, s)).length + Math.min(c.clicks - 1, other) >= 2 &&
    c.hand.some(
      (a) => isAgenda(a) && left(a) <= 3 + bonusAdvance(x) && (spec(a).points ?? 0) + r.points < r.goal,
    )
  )
}

function agendaRoom(x: Context, s: Server, f: Face) {
  const { corp: c, runner: r } = x.v
  const needed = left(f)
  if (finishLine(x, s, f, true)) {
    const points = spec(f).points ?? 0
    return plan(27 + points + (points + c.points >= c.goal ? 12 : 0), 'Install, advance and score in one turn.')
  }
  if (!s.ice.length && !s.root.length) {
    if (
      !x.m.disableBluff &&
      cover(x) &&
      needed <= 3 + bonusAdvance(x) &&
      (spec(f).points ?? 0) + r.points < r.goal
    ) {
      const n = x.v.servers.filter((s) => fresh(x, s)).length
      if (n >= (x.m.bluffSlot ?? 2))
        return plan(
          11,
          'Conceal the unadvanced agenda among new facedown assets. Score before a second round of runs.',
        )
    }
    return skip
  }
  const now = Math.max(0, needed - 3 - (x.easy ? 0 : bonusAdvance(x)))
  // Leave no more work than can be finished next turn. If that
  // requires an advance now, reserve the promised credits first.
  if (now > c.clicks - Number(x.v.phase !== 'choice')) return skip
  const income = now ? incomeOnAdvance(x) : 0
  const reserve = Math.max(0, c.credits - now + income)
  const guard = barrier(x, s, reserve)
  if (!s.ice.length || guard.tax < 1.3) return skip
  const mission = x.v.mission?.id
  const late = mission === 'seal' && x.v.turn >= goal.sealTurns - 3
  const minTax = late ? 2 : x.hard ? Math.min(r.credits + 4, fortress(x) ? 19 : 13) : x.easy ? 1.3 : 5
  // R&D running out can justify taking a calculated risk, never
  // offering a free steal. Wait to draw or finance another layer.
  if (!guard.stop && guard.tax < minTax && c.deck >= 6) return skip
  if (x.hard && !c.credits && now) return skip
  let score = x.easy ? 5.7 : x.hard ? (fortress(x) ? 12 : 10) : 7.7
  score += Math.min(12, guard.tax) * 0.13
  if (x.hard) {
    const later = needed - now
    const nextActions = Math.max(Math.ceil(later / 2), later - bonusAdvance(x))
    const after = reserve - guard.paid + c.clicks - 1 - now + (incomeOnAdvance(x) ? 1 : 0)
    if (after + 3 - nextActions < nextActions) score -= 3.2
    score += f.id === 'offworld_office' && c.credits < 10 ? 1 : (spec(f).points ?? 0) * 0.45
    if (c.points + (spec(f)?.points ?? 0) >= c.goal) score += 1.4
  }
  return plan(score, 'Keep the remote funded and finish this agenda on your next turn.')
}
// Keep a physical barrier on the mission server. A second type of ice
// matters more than another copy of an ice the rig can already cheaply pass.
function protectMission(x: Context, s: Server, f: Face, coverage: number): Plan | undefined {
  const { v, hard, easy } = x
  const mission = v.mission!
  const central = defendedCentral(x, s)
  if (mission.id === 'seal' && (s.id === 'rd' || s.id === 'hq')) return skip
  const signing = mission.id === 'envelopes' && mission.targets.includes(s.id)
  const ballot =
    mission.id === 'ballots' && mission.targets.includes(s.id) && !s.root.some((t) => spec(t)?.type === 'asset')
  if (!central && !signing && !ballot) return
  const guard = barrier(x, s, Infinity)
  const hold = mission.id === 'vault' || mission.id === 'clinic'
  const depth = hold ? 5 : easy ? 1 : signing ? 1 : ballot ? 3 : hard ? 3 : 2
  if (s.ice.length >= depth || coverage < 1.3) return
  const cost = s.ice.length + (spec(f).cost ?? 0)
  const short = Math.max(0, cost + guard.paid - v.corp.credits - v.corp.clicks)
  const base = hold
    ? 13
    : central
      ? easy
        ? 6
        : 10
      : signing
        ? mission.progress[0] === goal.envelopes - 1
          ? 17
          : 13
        : 7.4
  const covered = guard.stop && !hold ? (mission.id === 'seal' && s.ice.length === 1 ? 2 : 4) : 0
  const same = s.ice.some((t) => t.id === f.id)
  return plan(
    base + coverage * 0.37 - short * 0.6 - covered - Number(same) * 2 - s.ice.length * 1.1,
    ballot
      ? 'Protect a second remote to score in.'
      : 'Protect ' + s.label + ' before the Runner can reach this objective.',
  )
}

export const fortress = (x: Context) => x.hard && x.m.corpStyle?.fortress
export function corpInstall(x: Context, s: Server, f: Face): Plan {
  const { v, easy, hard } = x
  const { corp: c, runner: r } = v
  const agendas = c.hand.filter(isAgenda)
  const deployed = x.roots.some(isAgenda)
  const attrition = hard && x.m.corpStyle?.attrition
  const occupied = s.root.some((g) => spec(g)?.type === 'asset' || isAgenda(g))
  const budget = c.credits + c.clicks - 1
  const defense = protection(x, s, budget)
  const id = f.id!
  switch (spec(f)?.type) {
    case 'ice': {
      if (c.credits < s.ice.length) return skip
      if (v.mission) {
        const protect = protectMission(x, s, f, iceThreat(x, f, s))
        if (protect) return protect
        if (v.mission.id === 'ballots' && remote(s) && !v.mission.targets.includes(s.id)) return skip
      }
      const cost = spec(f).cost ?? 0
      const redTeam = has(v.rig, 'red_team')
      if (s.id === 'archives') {
        if (!hard || s.ice.length || cost > budget) return skip
        const urgent = c.discard.some(isAgenda)
        // Asset-heavy decks rarely have ice to spare for denying income.
        if (!urgent && !(redTeam && (x.m.corpStyle?.ice ?? 0) >= 0.3)) return skip
        const tax = iceThreat(x, f, s)
        if (tax < 1.3) return skip
        return plan(
          (urgent ? 10 : 5.6) + tax * 0.2 - cost * 0.22,
          urgent ? 'Guard the agendas in Archives.' : 'Cut off an easy source of credits for Red Team.',
        )
      }
      if (
        deployed &&
        s.ice.length &&
        v.servers.some(
          (room) => room.root.some(isAgenda) && protection(x, room, c.credits - s.ice.length) === 0,
        )
      )
        return skip
      const duplicate = s.ice.some((i) => i.id === id)
      const coverage = iceThreat(x, f, s)
      if (x.m.corpStyle?.swarm && x.m.corpStyle.ice < 0.23) {
        // Sparse ice protects cards in HQ and the top of R&D. An otherwise
        // undefended acceleration upgrade deserves the first spare layer.
        if (remote(s) && has(s.root, 'the_holo_man') && !s.ice.length)
          return plan(10, 'Protect the engine that lets you score in one turn.')
        if (!remote(s) && s.ice.length < 2) {
          return plan(
            (s.ice.length ? 7.5 : 10.6) + (s.id === 'hq' ? (agendas.length ? 0.5 : -2) : 0) + coverage * 0.08,
            'Use scarce ice where it restricts repeated central access.',
          )
        }
      }
      if (x.m.corpStyle?.horizontal && remote(s)) {
        if (s.ice.length)
          return plan(0.1, 'Use one ice per remote to maximize the strength of your operations.')
        return plan(
          (s.root.length ? 8.8 : 6.6) + coverage * 0.08,
          'Build multiple defended remotes to multiply credit or advancement effects.',
        )
      }
      let score: number
      if (remote(s)) {
        // Keep investments concentrated in one scoring server.
        if (!s.ice.length && v.servers.some((other) => remote(other) && other.ice.length)) return skip
        if (occupied && !s.root.some(isAgenda) && !has(s.root, 'urtica_cipher')) return skip
        if (!agendas.length && !deployed) score = hard ? 4.5 : 3.3
        else if (s.ice.length === 0) score = easy ? 5.5 : attrition ? 6 : fortress(x) ? 8 : hard ? 7.5 : 6.3
        else
          score =
            defense < (hard ? Math.min(r.credits + 5, 13) : easy ? 2 : 6)
              ? fortress(x)
                ? 6.55
                : hard
                  ? 7.3
                  : 6.9
              : 3.7
        if (coverage < 1.3) return skip
        if (hard && c.credits < s.ice.length + cost && deployed) score -= 3
      } else {
        const multiHQ = s.id === 'hq' && has(v.rig, 'docklands_pass')
        const pressure =
          s.id === 'rd'
            ? has(v.rig, 'conduit')
            : agendas.length > 1 || (agendas.length > 0 && multiHQ)
        score =
          s.id === 'rd'
            ? attrition
              ? 8
              : fortress(x)
                ? 4.55
                : 6.3
            : agendas.length
              ? attrition
                ? 8
                : fortress(x)
                  ? 4.45
                  : 6.25
              : 2.7
        if (pressure && hard) score += 1.1
        if (s.ice.length) {
          if (hard) score -= pressure && defense <= 10 ? 0.5 : fortress(x) ? 1.3 : 2.5
          else score -= pressure && defense <= 4 ? 1.5 : 3.2
        }
        // Once a breaker makes entry cheap, the first layer no longer
        // protects a concentrated HQ or stops repeat visits to R&D.
        if (hard && defense <= 2.5 && s.ice.length < 2 && coverage >= 3 && cost <= budget - s.ice.length) {
          if (s.id === 'hq') {
            // With strong ice and clicks to spare, move a lone short
            // agenda to a scoring remote instead of guarding it in hand.
            const canRush =
              !deployed &&
              agendas.length === 1 &&
              left(agendas[0]) <= 3 &&
              c.clicks >= 2 &&
              coverage >= 7 &&
              c.credits >= cost
            const risk = ((multiHQ ? 2 : 1) * agendas.length) / Math.max(1, c.hand.length - 1)
            const payoff = multiHQ || has(v.rig, 'red_team')
            if (!canRush && (risk >= 0.25 || (payoff && agendas.length)))
              score = Math.max(score, 8.1 + Math.min(1, risk))
            else if (payoff && !s.ice.length) score = Math.max(score, 5.4)
          } else if (pressure || s.ice.length) score = Math.max(score, pressure ? 8.3 : 6.1)
        }
        // Repeated cheap central visits can fund the next attack. Add
        // a payable tax even when no single layer will stop the Runner.
        const runIncome = redTeam || has(v.rig, 'pennyshaver') || r.identity.id === 'zahya_sadeghi_versatile_smuggler'
        if (
          hard && runIncome && (s.id === 'rd' || agendas.length || redTeam) &&
          defense < 4.5 && coverage >= 1.3 && s.ice.length < 3 && cost <= budget - s.ice.length
        )
          score = Math.max(score, multiHQ && agendas.length ? 9 : 8)
      }
      score +=
        (attrition ? 0.85 : fortress(x) ? 0.16 : hard ? 0.2 : 0.31) * (coverage - 3.2) -
        Math.max(0, cost - budget) * 0.42
      score -= s.ice.length * 0.95 + (duplicate ? 1.3 : 0) + cost * 0.065
      return plan(
        score,
        remote(s)
          ? 'Protect a remote before installing an agenda. Keep credits available to rez this ice.'
          : s.id === 'rd'
            ? 'Force the Runner to deal with ice before seeing your next draw.'
            : 'Protect agendas in HQ from repeated random accesses.',
      )
    }
    case 'agenda': {
      if (deployed) return skip
      if (
        v.mission?.id === 'seal' &&
        (spec(f).points ?? 0) === 1 &&
        c.points + 1 < goal.seal &&
        c.deck > 4 &&
        v.turn <= goal.sealTurns - 2
      )
        return skip
      if (occupied && !s.root.some(trap)) {
        const immediate = finishLine(x, s, f, true)
        if (
          !immediate ||
          (immediate.uid && s.root.some((p) => p.uid === immediate.uid && spec(p).type === 'asset'))
        )
          return skip
        return plan(24 + (spec(f).points ?? 0), 'Replace an asset and score immediately.')
      }
      const room = agendaRoom(x, s, f)
      if (v.mission && room !== skip) {
        const { id: mission, progress, targets } = v.mission
        if (mission === 'line' && s.ice.length)
          return plan(room.score + 6, 'Score here while ice protects the remote.')
        if (mission === 'ballots' && (targets.includes(s.id) || s.id === 'new'))
          return plan(room.score + 5, 'Use a remote you haven’t scored from yet.')
        if (mission === 'fraud' && !progress[1])
          return plan(room.score + (id === 'tomorrows_headline' ? 5 : 1), 'Score one agenda for the objective.')
        if (mission === 'seal') return plan(room.score + (spec(f).points ?? 0), 'Score before the deadline.')
      }
      return room
    }
    case 'asset': {
      if (occupied) return skip
      if (
        v.mission?.id === 'envelopes' &&
        s.id === 'new' &&
        !trap(f) &&
        v.mission.progress[0] === goal.envelopes - 1 &&
        v.mission.targets.length
      )
        return skip
      if (cover(x) && !s.ice.length && !s.root.length && (!spec(f).unique || !has(x.roots, id)))
        return plan(9.75, 'Build several plausible remote servers to conceal your scoring attempt.')
      if (id === 'urtica_cipher') {
        if (has(x.roots, id) || deployed) return skip
        return plan(
          easy ? 1.6 : hard && r.hand.length < 4 && c.clicks >= 2 ? 6.9 : 3.3,
          'Install the ambush as if it were an agenda. Keep it facedown.',
        )
      }
      if (has(x.roots, id) && (spec(f).unique || !x.m.corpStyle?.swarm)) return skip
      if (s.ice.length && !x.m.corpStyle?.horizontal && !trap(f) && id !== 'spin_doctor') return skip
      if (s.ice.length && x.m.corpStyle?.horizontal)
        return plan(9.1, 'Complete a defended remote to strengthen your operations.')
      if (trap(f))
        return plan(id === 'cerebral_overwriter' ? 6.8 : 3.4, 'Set an ambush on a plausible scoring server.')
      if (id === 'spin_doctor') return plan(c.hand.length < 4 || recycle(x) ? 8 : 4, economy)
      if (id === 'working_prototype') return plan(12, economy)
      if (id === 'b_1001' && !has(x.roots, id)) return plan(8, damage)
      if (x.m.corpStyle?.swarm && /when your turn begins|whenever you rez/i.test(spec(f).text))
        return plan(8, economy)
      return plan(
        id === 'nico_campaign' ? 7.1 : c.credits <= 8 ? 6.7 : 4.3,
        'An economy asset turns this remote into a source of credits.',
      )
    }
    case 'upgrade':
      if (has(s.root, id) || (spec(f).unique && has(x.roots, id))) return skip
      if (['the_holo_man', 'vladisibirsk_city_grid', 'hype_machine'].includes(id) && remote(s))
        return plan((id === 'the_holo_man' ? 11 : 8) + s.ice.length * 0.2 - Number(occupied), acceleration)
      if (id === 'flagship' || id === 'the_red_room')
        return plan(s.id === 'rd' ? 7.8 : 5, 'Guard a central server.')
      if (id === 'anoetic_void' && remote(s) && s.ice.length) return plan(8.1, 'Protect your scoring remote.')
      return remote(s) && s.ice.length && !has(s.root, id)
        ? plan(id === 'manegarm_skunkworks' ? 6.7 : 3.5, 'A remote can have both an upgrade and an agenda.')
        : skip
    default:
      return skip
  }
}

export const economy = 'Use this card to get more out of each click.'
export const damage = 'Exploit a window to deal damage before the Runner can recover.'
export const acceleration = 'Keep a way to score without leaving the agenda exposed.'
