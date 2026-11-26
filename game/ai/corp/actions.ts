import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { serverDefense, trap } from './defense.ts'
import { corpInstall, defaultServer } from './install.ts'
import { missionAction } from './mission.ts'
import {
  bonusAdvance,
  canConcealAgenda,
  canScoreByAdvancing,
  fortress,
  plausibleDecoy,
  incomeOnAdvance,
  prioritizeScore,
  scoringPosition,
  type ScoringPosition,
} from './scoring.ts'
import { acceleration, damage, economy, playOperation, agendasInArchives, tags } from './tactics.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from '../shared.ts'

// Score one menu at a time. Mission objectives can override ordinary
// strategy; otherwise secure the scoring line before considering other plays.
export function corpPolicy(x: Context) {
  let position: ScoringPosition | undefined
  return (a: Action, f?: Face): Plan => {
    const mission = missionAction(x, a, f)
    if (mission) return mission
    position ??= scoringPosition(x)
    return prioritizeScore(x, position, a, f) ?? corpAction(x, position, a, f)
  }
}

function corpAction(x: Context, position: ScoringPosition, a: Action, f?: Face): Plan {
  const { v, hard } = x
  const money = v.corp.credits
  const { installed, fullBudget } = position
  const reserve = hard ? 14 : 9
  switch (a.kind) {
    case 'credit': {
      let score = 0.8
      if (money < fullBudget) score = 7.2
      else if (money < 3) score = 6.8
      else if (money < 5) score = 5
      else if (money < reserve) score = fortress(x) ? 3 : 3.3
      return plan(score, 'Ice only protects your agenda if you can pay its rez cost.')
    }
    case 'draw':
      return draw(x, position, reserve)
    case 'score':
      return plan(40, 'This agenda is ready. Scoring it costs no click.')
    case 'advance':
      return f ? advance(x, f) : skip
    case 'rez':
      return f?.id ? rez(x, position, f) : skip
    case 'ability':
      return f?.id ? ability(x, position, a, f, reserve) : skip
    case 'expend':
      if (f?.id === 'angelique_garza_correa' && !v.runner.hand.length) return plan(80, damage)
      if (f?.id === 'tree_line' && v.servers.some((s) => s.ice.some((i) => i.id === 'pharos' && counters(i) < 3)))
        return plan(9, 'Reach three advancements on Pharos with a single click.')
      return skip
    case 'purge': {
      const conduit = v.rig.find((t) => t.id === 'conduit')
      return plan(
        hard && !installed && counters(conduit, 'virus') >= 3 ? 7.6 : 0,
        'Purge virus counters to reduce the number of R&D cards the Runner can access.',
      )
    }
    case 'trash-resource':
      return plan(hard && money > 5 ? 5.2 : 0, 'Remove the Runner’s income while they are tagged.')
    case 'play':
      if (!f?.id) return skip
      return a.server
        ? corpInstall(x, x.server(a.server) ?? defaultServer, f)
        : playOperation(x, f, installed)
    default:
      return skip
  }
}

function draw(x: Context, position: ScoringPosition, reserve: number): Plan {
  const { hard, roots } = x
  const { installed, location, fullBudget } = position
  const c = x.v.corp
  const money = c.credits
  if (hard && has(roots, 'anoetic_void') && c.deck > 3 && c.hand.length < c.handSize) {
    const spare = c.hand.filter((t) => !isAgenda(t)).length
    if (location && has(location.root, 'anoetic_void') && money >= fullBudget && spare < 2)
      return plan(10, 'Draw to pay for Anoetic Void without putting an agenda in Archives.')
    if (money >= 5 && spare < 4)
      return plan(7, 'Four spare cards let Anoetic Void stop two runs through the same ice.')
  }
  if (x.m.corpStyle?.horizontal && c.deck >= 4 && c.hand.length <= c.handSize && money >= 4)
    return plan(6, 'Look for the tools to turn established remotes into a score.')
  let score = 0
  if (!c.deck) score = -100
  else if (!installed && !c.hand.some(isAgenda) && c.hand.length < c.handSize) score = fortress(x) ? 2.6 : 4.7
  else if (c.hand.length < 3) score = 3.8
  else if (money >= reserve && c.deck > 6) score = 1.4
  return plan(score, 'Look for the next agenda or another way to protect it.')
}

function advance(x: Context, f: Face): Plan {
  const { v, easy, hard } = x
  const money = v.corp.credits
  const id = f.id
  if (id === 'vladisibirsk_city_grid' && counters(f) < 2) return plan(8.7, acceleration)
  if (id === 'clearinghouse' && counters(f) <= v.runner.hand.length) return plan(7, damage)
  if (id === 'ubiquitous_vig' && counters(f) < 3) return plan(6.7, economy)
  if (id === 'cerebral_overwriter' && counters(f) < 2 && money >= 4) return plan(6.8, damage)
  if (isAgenda(f)) {
    const scoreNow = canScoreByAdvancing(x, f)
    const location = v.servers.find(s => s.root.includes(f))
    // Avoid identifying a facedown agenda when the following turn already
    // has enough clicks to score, including a possible Seamless Launch.
    const nextTurn = 3 + (easy ? 0 : bonusAdvance(x))
    if (left(f) <= 0 || (f.installedThisTurn && left(f) <= nextTurn && !scoreNow)) return skip
    if (scoreNow && f.installedThisTurn) return plan(27, 'Finish scoring before the Runner gets a turn.')
    if (
      !scoreNow &&
      location &&
      !serverDefense(x, location, money - 1 + (counters(f) ? 0 : incomeOnAdvance(x))).tax
    )
      return skip
    return plan(
      scoreNow ? 16 : 11,
      'Each basic advance costs one click and one credit. Meet the requirement, then score.',
    )
  }
  if (id === 'urtica_cipher' && counters(f) < 2)
    return plan(
      counters(f) ? 3.1 : 6.1,
      'Advancing this facedown ambush makes it look like an agenda and increases its damage.',
    )
  if (id === 'pharos' && counters(f) < 3 && money > 6)
    return plan(
      hard && v.servers.some((s) => remote(s) && s.ice.includes(f)) ? 5 : 2.6,
      'At three advancements Pharos becomes much more expensive to break.',
    )
  return skip
}

function rez(x: Context, position: ScoringPosition, f: Face): Plan {
  const { v, hard } = x
  const { location, scoreNow, fullBudget } = position
  const c = v.corp
  const money = c.credits
  const style = x.m.corpStyle
  const id = f.id!
  if (canConcealAgenda(x)) {
    if (v.servers.some((s) => plausibleDecoy(s) && s.root.includes(f))) return skip
  } else {
    if (id === 'working_prototype') return plan(19, economy)
    if (
      (id === 'warm_reception' || id === 'wage_workers') &&
      style?.swarm &&
      !style.horizontal &&
      c.credits < 6
    )
      return skip
    if (
      spec(f).type === 'asset' &&
      !trap(f) &&
      !['regolith_mining_license', 'nico_campaign', 'plutus'].includes(id)
    ) {
      if (id === 'spin_doctor')
        return c.deck < 2 ? skip : plan(c.hand.length < 5 || agendasInArchives(x) ? 9 : 0, economy)
      return plan(7, economy)
    }
    if (
      [
        'the_holo_man',
        'vladisibirsk_city_grid',
        'la_costa_grid',
        'tranquility_home_grid',
        'vovo_ozetti',
        'the_red_room',
        'mahkota_langit_grid',
        'cayambe_grid',
      ].includes(id)
    )
      return plan(7, acceleration)
  }
  if (spec(f)?.type === 'ice') {
    const s = x.server(v.run?.server)
    if (location && s !== location && money - (spec(f).cost ?? 0) < fullBudget) return skip
    if (hard && s?.id === 'hq' && !c.hand.some(isAgenda) && money < 6 && !has(v.rig, 'red_team'))
      return skip
    return plan(14, 'Rezzing the approached ice makes the Runner face its subroutines.')
  }
  if (id === 'regolith_mining_license' && c.clicks && v.active === 'corp' && !scoreNow)
    return plan(8, 'Rez the mine so you can take three credits at a time.')
  // Wait until the payout window. If the Runner trashes Nico first,
  // the Corp keeps the two rez credits and its ice budget intact.
  if (id === 'nico_campaign' && (hard ? v.phase === 'start-window' && v.active === 'corp' : !scoreNow))
    return plan(9, 'Rez before turn-beginning abilities resolve to collect the first payout.')
  if (v.run && x.server(v.run.server)?.root.includes(f) && spec(f)?.type === 'upgrade')
    return plan(10, 'Rez the upgrade before the Runner reaches this server.')
  return skip
}

function ability(x: Context, position: ScoringPosition, a: Action, f: Face, reserve: number): Plan {
  const { v } = x
  const { installed, location, fullBudget } = position
  const { corp: c, runner: r } = v
  const id = f.id
  const own = v.active === 'corp'
  if (id === 'false_lead' && !own && r.clicks === 2 && (tags(x) > 0 || installed)) return plan(18, damage)
  if (
    id === 'spin_doctor' &&
    (agendasInArchives(x) || c.deck <= 4 || (v.run && x.server(v.run.server)?.root.includes(f)))
  )
    return plan(17, 'Shuffle accessible cards back into R&D.')
  if (id === 'earth_station_sea_headquarters' && v.servers.some((s) => remote(s) && s.ice.length))
    return plan(installed ? 11 : 5.5, 'Make runs against your remote six credits more expensive.')
  const canEndRun = id === 'b_1001' || id === 'the_red_room' || id === 'leo_construction_labor_solutions'
  if (canEndRun && v.run && (!location || location === x.server(v.run.server)))
    return plan(15, 'End the run before access.')
  if (own) {
    if (id === 'working_prototype')
      return plan(c.credits < 12 ? (a.abilityMode === 'return-resource' ? 14 : 13) : 1, economy)
    if (
      id === 'epiphany_analytica_nations_undivided' &&
      has(x.roots, 'the_holo_man') &&
      c.clicks >= 3 &&
      c.credits >= 5
    )
      return plan(23, 'Install an agenda from R&D so the upgrade can place three counters.')
    if (id === 'nanoetching_matrix' || id === 'synapse_global_faster_than_thought')
      return plan(c.credits < 15 ? 8 : 1, economy)
    if (id === 'humanoid_resources' || id === 'epiphany_analytica_nations_undivided') return plan(8.2, economy)
    if (id === 'calvin_b4l3y' && c.deck > 4) return plan(c.hand.length < 4 ? 6 : 0, economy)
  }
  if (id === 'regolith_mining_license')
    return plan(
      c.credits < Math.max(fullBudget, reserve) ? 8.4 : c.credits < 16 ? 3.6 : 0.9,
      'Taking three credits from the mine is more efficient than a basic credit action.',
    )
  if (id === 'nico_campaign') return plan(9, 'Collect credits before your turn begins.')
  return skip
}
