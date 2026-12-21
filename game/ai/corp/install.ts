import { installHostUid } from '../../engine/installLocation.ts'
import { historicalUpgrade } from './historical.ts'
import { baseDesign } from '../../reboot.ts'
import { corpTraits } from '../traits.ts'
import { advanceable, cardHints } from '../../registry.ts'
import { goal } from '../../story/setup.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'
import { scoringDefense, trap } from './defense.ts'
import { winningContest } from './contest.ts'
import { assetCover, plausibleDecoy } from './decoy.ts'
import { nextScore } from './scoreAgain.ts'
import { installIce } from './icePlacement.ts'
import { cashOutAfterInstall } from './strategy.ts'
import { agendaRoom, canConcealAgenda, findScoringLine, secondAgendaWin } from './scoring.ts'
import { acceleration, damage, economy, agendasInArchives } from './tactics.ts'

// Install on a permanent host when offered. This saves both the rez
// discount and the normal asset/agenda slot in the scoring room.
export function hostedInstall(x: Context, target: string, f: Face) {
  const uid = installHostUid(target)
  if (!uid) return
  const h = x.face(uid)
  if (spec(f).type === 'ice' && h && !h.suppressed &&
      cardHints[h.id!]?.supportsServer === 'hostBioroid' && !h.hosted?.length)
    return plan(4 + Math.min(5, spec(f).cost ?? 0), economy)
  if (spec(f).type !== 'asset') return
  const discount = !h?.suppressed && cardHints[h?.id ?? '']?.hostAssetDiscount
  if (discount) return plan(8 + Math.min(discount, spec(f).cost ?? 0), economy)
}

// Both ordinary play and effect-supplied installs use the same destination policy.
export function corpInstall(x: Context, s: Server, f: Face): Plan {
  const occupied = s.root.some((g) => spec(g)?.type === 'asset' || isAgenda(g))
  switch (spec(f)?.type) {
    case 'ice':
      return installIce(x, s, f, occupied)
    case 'agenda':
      return installAgenda(x, s, f, occupied)
    case 'asset':
      return occupied ? skip : installAsset(x, s, f)
    case 'upgrade':
      return installUpgrade(x, s, f, occupied)
    default:
      return skip
  }
}

function installAgenda(x: Context, s: Server, f: Face, occupied: boolean): Plan {
  const { v } = x
  const c = v.corp
  if (x.roots.some(isAgenda)) return !occupied && c.hand.includes(f) && secondAgendaWin(x, f, true)
    ? plan(38, 'Install, advance and score in one turn.') : skip
  if (
    v.mission?.id === 'seal' &&
    (spec(f).points ?? 0) === 1 &&
    c.points + 1 < goal.seal &&
    c.deck > 4 &&
    v.turn <= goal.sealTurns - 2
  )
    return skip
  if (occupied && !s.root.some(trap)) {
    const immediate = findScoringLine(x, s, f, true)
    if (immediate) {
      if (immediate.uid && s.root.some((p) => p.uid === immediate.uid && spec(p).type === 'asset')) return skip
      return plan(24 + (spec(f).points ?? 0), 'Replace an asset and score immediately.')
    }
    // A full set of income servers must not strand an agenda in HQ.
    // Retire a replaceable economy asset only when the defense can
    // support an actual next-turn score. Keep engines and steal taxes.
    if (!x.strategy.shared || !s.ice.length) return skip
    const asset = s.root.find(p => spec(p).type === 'asset')
    if (!asset) return skip
    const income = x.m.corpStyle?.horizontal && c.credits >= 10 &&
      ['nico_campaign', 'regolith_mining_license', 'public_health_portal'].includes(asset.id!)
    // Keep active engines, stored cards and protection for other agendas.
    // A second income source of the same kind can keep paying while
    // the stronger remote opens for a score.
    if (!income) {
      if (!x.opponent?.list || v.phase !== 'action' || asset.hosted?.length ||
          asset.id === 'magistrate_revontulet') return skip
      if (asset.rezzed && !cardHints[asset.id!]?.recycleArchives) {
        const redundant = c.credits >= 10 && corpTraits.income.has(asset.id!) && !corpTraits.priorityAssets.has(asset.id!) &&
          x.roots.some(t => t.uid !== asset.uid && t.id === asset.id && t.rezzed && !t.suppressed)
        if (!redundant) return skip
      }
      // Scoring empties the root. Give decks building a Flood the Market
      // finish time to assemble it while there are still plenty of draws.
      if (x.strategy.expandRemotes && c.deck > 2 * c.goal &&
          c.points + (spec(f).points ?? 0) < c.goal) return skip
    }
    const room = { ...s, root: s.root.filter(t => t !== asset) }
    const servers = v.servers.map(t => t.id === s.id ? room : t)
    const corp = { ...c, discard: [...c.discard, asset] }
    const next = { ...x, v: { ...v, servers, corp }, roots: x.roots.filter(t => t !== asset) }
    const replacement = agendaRoom(next, room, f)
    if (replacement === skip) return skip
    if (income) return plan(replacement.score - 0.8, 'Replace an income asset to score behind its ice.')
    const funds = c.credits - left(f)
    if (replacement.score < 10 || funds < 0 ||
        winningContest(next, room, f, scoringDefense(next, room, funds), funds)) return skip
    return plan(replacement.score - 1, 'Free a defended remote to score while the Runner lacks an answer.')
  }
  const room = agendaRoom(x, s, f)
  if (room.score >= 10 && room.score < 20 && x.opponent?.list && v.phase === 'action' && c.hand.includes(f)) {
    const next = nextScore(x, s, f, true)
    // Keep the bonus below the value of one extra point on the first
    // score unless the second agenda would finish the game.
    if (next) return plan(room.score + (next.wins ? 0.9 : 0.3),
      'Score this agenda first to open a second scoring window next turn.')
  }
  if (v.mission && room !== skip) {
    const { id: mission, progress, targets } = v.mission
    if (mission === 'line' && s.ice.length)
      return plan(room.score + 6, 'Score here while ice protects the remote.')
    if (mission === 'ballots' && (targets.includes(s.id) || s.id === 'new'))
      return plan(room.score + 5, 'Use a remote you haven’t scored from yet.')
    if (mission === 'fraud' && !progress[1])
      return plan(room.score + (f.id === 'tomorrows_headline' ? 5 : 1), 'Score one agenda for the objective.')
    if (mission === 'seal') return plan(room.score + (spec(f).points ?? 0), 'Score before the deadline.')
  }
  return room
}

// On the last click even a mine cannot pay before the Runner can
// trash it. Keep the card as cover in HQ when money is plentiful.
export function exposedIncome(x: Context, s: Server, f: Face) {
  const { corp: c, runner: r, rig } = x.v
  if (!x.hard || !x.strategy.shared || x.v.phase !== 'action' || c.clicks !== 1 ||
      c.credits < 10 || c.hand.length > c.handSize || s.ice.length || s.root.length ||
      !cardHints[f.id!]?.deferredIncome) return false
  return has(rig, 'gourmand') || (r.identity.id === 'rene_loup_arcemont_party_animal' &&
    (has(rig, 'demolisher') || (has(rig, 'carnivore') && r.hand.length >= 2)))
}

// Price only defenses we can afford while arming and firing this trap.
function ambushRoom(x: Context, s: Server, f: Face) {
  if (x.easy || !advanceable.has(f.id!) || (!s.ice.length && !s.root.length)) return 0
  const c = x.v.corp
  const hit = cardHints[f.id!]?.accessDamage
  if (!hit || c.credits < hit.cost) return 0
  const fee = hit.cost
  const advances = hit.perAdvancement ? Math.min(2, c.clicks - 1, c.credits - fee) : 0
  if (hit.base + advances <= 0) return 0
  const guard = scoringDefense(x, s, Math.max(0, c.credits - advances - fee))
  // A costly but passable room can collect both the toll and the hit.
  if (guard.stop) return 0.5
  return guard.tax >= 1 ? Math.min(1, 0.4 + guard.tax / 10) : 0
}

function installAsset(x: Context, s: Server, f: Face): Plan {
  const { v, hard, easy } = x
  const { corp: c, runner: r } = v
  const id = f.id!
  if (
    v.mission?.id === 'envelopes' &&
    s.id === 'new' &&
    !trap(f) &&
    v.mission.progress[0] === goal.envelopes - 1 &&
    v.mission.targets.length
  )
    return skip
  if (canConcealAgenda(x) && !s.ice.length && !s.root.length && (!spec(f).unique || !has(x.roots, id)))
    return plan(9.75, 'Build several plausible remote servers to conceal your scoring attempt.')
  const hit = cardHints[id]?.accessDamage
  if (hit?.perAdvancement && hit.base && trap(f)) {
    if (has(x.roots, id) || x.roots.some(isAgenda)) return skip
    if (!plausibleDecoy(x, s, f)) {
      if (!assetCover(x, f, false) || hit.cost > c.credits) return skip
      // Leave the strongest room open for the actual score. A cheap
      // secondary remote invites a check and the base hit costs no advance.
      const guard = scoringDefense(x, s, c.credits - hit.cost)
      const cheap = !guard.stop && guard.tax <= 2
      return plan((cheap && c.clicks >= 2 && hit.base >= r.hand.length ? 6.9 : 3.3) +
        (cheap && s.ice.length ? 0.5 : 0), damage)
    }
    return plan(
      (easy ? 1.6 : hard && r.hand.length < 4 && c.clicks >= 2 ? 6.9 : 3.3) + ambushRoom(x, s, f),
      'Install the ambush as if it were an agenda. Keep it facedown.',
    )
  }
  // Even a duplicate unique asset can stay facedown and power both
  // operations. Prefer a different asset if it can fill the same room.
  const spare = has(x.roots, id) && (spec(f).unique || !x.m.corpStyle?.swarm)
  if (baseDesign(id) === 'jackson_howard' && !spare && !s.ice.length && (agendasInArchives(x) || c.hand.filter(isAgenda).length >= 2))
    return plan(10, 'Keep agendas out of vulnerable servers and Archives.')
  if (spare && !(x.opponent?.list && x.strategy.expandRemotes && !s.root.length && s.ice.length)) return skip
  if (s.ice.length && !x.strategy.expandRemotes && !trap(f) &&
      (!cardHints[id]?.recycleArchives || (hard && c.hand.some(isAgenda) && !x.roots.some(isAgenda)))) return skip
  if (s.ice.length && x.strategy.expandRemotes && x.strategy.reserveRoom &&
      c.hand.some(isAgenda) && !x.roots.some(isAgenda)) return skip
  if (s.ice.length && x.strategy.expandRemotes)
    return plan((!s.root.length && cashOutAfterInstall(x) ? 9.7 : 9.1) - (spare ? 0.1 : 0),
      'Complete a defended remote to strengthen your operations.')
  if (trap(f) || id === 'toshiyuki_sakai') {
    if (hit && !plausibleDecoy(x, s, f)) {
      if (hit.perAdvancement && c.clicks >= 2 && c.credits > hit.cost && assetCover(x, f, true))
        return plan(4.6, 'Advance a card that can use the counters.')
      // A generic advanceable asset may also cash out its counters
      // without an access. Keep its ordinary utility, not a room bonus.
      return hit?.core ? skip : plan(2.7, 'Advance a card that can use the counters.')
    }
    const armed = hit?.core && hit.perAdvancement && c.clicks >= 2 && c.credits > hit.cost
    return plan((armed ? 6.8 : 3.4) + ambushRoom(x, s, f), 'Set an ambush on a plausible scoring server.')
  }
  // A larger hand limit makes the draw safer, but does not make a
  // four-card hand short on options. Leave room for income installs.
  if (cardHints[id]?.recycleArchives) return plan(c.hand.length < 4 || agendasInArchives(x) ? 8 : 4, economy)
  if (id === 'working_prototype') return plan(12, economy)
  if (id === 'b_1001' && !has(x.roots, id)) return plan(8, damage)
  if (x.m.corpStyle?.swarm && corpTraits.swarmAssets.has(id))
    return plan(8, economy)
  if (exposedIncome(x, s, f)) return skip
  return plan(
    id === 'nico_campaign' ? 7.1 : c.credits <= 8 ? 6.7 : 4.3,
    'An economy asset turns this remote into a source of credits.',
  )
}

// Move Adrian Seis to a scoring attempt, then back to a central between scores.
export function seisPriority(x: Context, s: Server) {
  if (s.root.some(isAgenda)) return 9
  if (s.id === 'hq' && x.v.corp.hand.filter(isAgenda).length >= 2) return 8
  return s.id === 'rd' ? 7.8 : 0
}

function installUpgrade(x: Context, s: Server, f: Face, occupied: boolean): Plan {
  const id = f.id!
  if (has(s.root, id) || (spec(f).unique && has(x.roots, id))) return skip
  const historical = historicalUpgrade(x, s, f)
  if (historical) return historical
  if (id === 'adrian_seis' && x.hard)
    return plan(seisPriority(x, s), 'Use Adrian Seis to deny access to agendas.')
  if (['the_holo_man', 'vladisibirsk_city_grid', 'hype_machine'].includes(id) && remote(s))
    return plan((id === 'the_holo_man' ? 11 : 8) + s.ice.length * 0.2 - Number(occupied), acceleration)
  if (id === 'flagship' || id === 'the_red_room')
    return plan(s.id === 'rd' ? 7.8 : 5, 'Guard a central server.')
  if (id === 'anoetic_void' && remote(s) && s.ice.length) return plan(8.1, 'Protect your scoring remote.')
  return remote(s) && s.ice.length
    ? plan(id === 'manegarm_skunkworks' ? 6.7 : 3.5, 'A remote can have both an upgrade and an agenda.')
    : skip
}
