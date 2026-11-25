import { goal } from '../story/setup.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import {
  acceleration,
  barrier,
  bonusAdvance,
  corpInstall,
  cover,
  damage,
  defaultServer,
  economy,
  finishLine,
  fortress,
  fresh,
  iceThreat,
  incomeOnAdvance,
  mindDamage,
  protectedRemotes,
  recycle,
  tags,
  trap,
} from './corpPlans.ts'
import { defendedCentral } from './mission.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, skip, spec } from './shared.ts'

function special(x: Context, a: Action, f: Face): Plan | undefined {
  const { v, m } = x,
    c = v.corp,
    r = v.runner,
    id = f.id!,
    style = m.corpStyle
  const installed = x.roots.find(isAgenda)
  const defended = installed && v.servers.find((s) => s.root.includes(installed))
  const own = v.active === 'corp'
  const grip = r.hand.length
  if (a.kind === 'advance') {
    if (id === 'vladisibirsk_city_grid' && counters(f) < 2) return plan(8.7, acceleration)
    if (id === 'clearinghouse' && counters(f) <= grip) return plan(7, damage)
    if (id === 'ubiquitous_vig' && counters(f) < 3) return plan(6.7, economy)
    if (id === 'cerebral_overwriter' && counters(f) < 2 && c.credits >= 4) return plan(6.8, damage)
  }
  if (a.kind === 'expend' && id === 'angelique_garza_correa' && grip === 0) return plan(80, damage)
  if (a.kind === 'ability') {
    if (id === 'false_lead' && !own && r.clicks === 2 && (tags(x) > 0 || installed)) return plan(18, damage)
    if (
      id === 'spin_doctor' &&
      (recycle(x) || c.deck <= 4 || (v.run && x.server(v.run.server)?.root.includes(f)))
    )
      return plan(17, 'Shuffle accessible cards back into R&D.')
    if (id === 'earth_station_sea_headquarters' && v.servers.some((s) => remote(s) && s.ice.length))
      return plan(installed ? 11 : 5.5, 'Make runs against your remote six credits more expensive.')
    if (v.run && /end (the|this) run/i.test(a.label) && (!defended || defended === x.server(v.run.server)))
      return plan(15, 'End the run before access.')
    if (!own) return
    if (id === 'working_prototype')
      return plan(c.credits < 12 ? (/gain 6/.test(a.label) ? 14 : 13) : 1, economy)
    if (
      id === 'epiphany_analytica_nations_undivided' &&
      has(x.roots, 'the_holo_man') &&
      c.clicks >= 3 &&
      c.credits >= 5
    )
      return plan(23, 'Install an agenda from R&D so the upgrade can place three counters.')
    if (/gain [2-9] credits/i.test(a.label)) return plan(c.credits < 15 ? 8 : 1, economy)
    if (id === 'humanoid_resources' || id === 'epiphany_analytica_nations_undivided') return plan(8.2, economy)
    if (id === 'calvin_b4l3y' && c.deck > 4) return plan(c.hand.length < 4 ? 6 : 0, economy)
  }
  if (a.kind === 'rez' && !cover(x)) {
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
        return c.deck < 2 ? skip : plan(c.hand.length < 5 || recycle(x) ? 9 : 0, economy)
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
  if (a.kind !== 'play' || a.server) return
  switch (id) {
    case 'end_of_the_line':
      return plan(grip < 4 ? 80 : 10, damage)
    case 'mindscaping':
      return plan(mindDamage(x, false) ? 79 : 9, mindDamage(x, false) ? damage : economy)
    case 'measured_response':
      return plan(r.credits < 8 && grip < 4 ? 80 : 12, damage)
    case 'backroom_machinations':
    case 'myoshu':
      return plan(26, 'Score the operation for extra agenda points.')
    case 'ip_enforcement':
      if (c.clicks < 3 || c.credits < 7 || !x.roots.some((t) => t.id === 'the_holo_man' && t.rezzed))
        return skip
      return r.scored.some((t) => (spec(t).points ?? 99) <= Math.min(tags(x), c.credits))
        ? plan(24, 'Take back a stolen agenda.')
        : skip
    case 'oppo_research':
      return plan(c.clicks === 1 ? 19 : -5, 'Give tags at the end of the turn to enable a follow-up.')
    case 'bigger_picture':
      return plan(8, economy)
    case 'public_trail':
      if (style?.punish && has(c.hand, 'end_of_the_line')) return plan(c.credits >= 7 ? 18 : 3, damage)
      return
    case 'distributed_tracing':
      return plan(style?.punish ? 10 : 2, damage)
    case 'hypoxia':
      return plan(grip === 0 ? 80 : 11, damage)
    case 'napd_cordon':
    case 'next_activation_command':
    case 'argus_crackdown':
    case 'sync_rerouting':
      return plan(installed && c.clicks === 1 ? 12 : 0, 'Protect an installed agenda through the Runner turn.')
    case 'top_down_solutions':
    case 'red_level_clearance':
    case 'key_performance_indicators':
      return plan(9.3, economy)
    case 'fully_operational':
      return plan(protectedRemotes(x) ? 9.5 : 4, economy)
    case 'sprint':
      return plan(
        c.deck >= 4 && (c.hand.filter(isAgenda).length >= 2 || !installed) ? 8 : 0,
        'Cycle cards and return extra agendas to R&D.',
      )
    case 'petty_cash':
      return plan(9, economy)
    case 'nanomanagement':
    case 'big_deal':
    case 'shipment_from_vladisibirsk':
      return skip
    case 'hedge_fund':
    case 'hansei_review':
    case 'government_subsidy':
    case 'predictive_planogram':
      return
    default:
      if (spec(f).type === 'operation' && /gain [3-9]\[credit\]/i.test(spec(f).text))
        return plan(c.credits < 13 ? 7.8 : 3, economy)
  }
}

export function corp(x: Context, a: Action, f?: Face): Plan {
  const { v, easy, hard, roots } = x
  const { corp: c, runner: r } = v
  const id = f?.id ?? ''
  const money = c.credits
  const reserve = hard ? 14 : 9
  if (v.mission) {
    const { id: mission, progress } = v.mission
    const attacked = v.run && x.server(v.run.server)
    if (attacked && defendedCentral(x, attacked) && a.kind === 'rez' && spec(f)?.type === 'ice' && f) {
      // A taxing outer layer can leave the only hard stop unaffordable.
      const inner = { ...attacked, ice: attacked.ice.slice(0, attacked.ice.indexOf(f)) }
      const fee = Number(a.label.match(/· (\d+) cr/)?.[1] ?? spec(f).cost ?? 0)
      const keep = barrier(x, inner, money),
        behind = barrier(x, inner, money - fee)
      if (
        iceThreat(x, f, attacked) + behind.tax < keep.tax ||
        (keep.stop && !behind.stop && iceThreat(x, f, attacked) < 7)
      )
        return skip
      return plan(25, 'Stop this breach even if the server holds no agendas.')
    }
    if (mission === 'seal') {
      if (a.kind === 'play' && id === 'hedge_fund' && money <= 6)
        return plan(22, 'Fund both Archives and the scoring remote before spending below five.')
      if (a.kind === 'play' && spec(f)?.type === 'ice' && money < 6 && roots.some(isAgenda)) return skip
    }
    if (
      mission === 'seal' &&
      a.kind === 'draw' &&
      !c.hand.some((t) => (spec(t)?.points ?? 0) >= Math.min(goal.seal - c.points, 2)) &&
      !roots.some(isAgenda) &&
      c.deck > 4 &&
      c.hand.length <= c.handSize
    )
      return plan(7.1, 'Look for enough agenda points to finish by the deadline.')
    if (mission === 'fraud' && progress[0] < goal.fraud) {
      if (a.kind === 'play' && ['public_trail', 'oppo_research'].includes(id))
        return plan(id === 'oppo_research' ? 21 : 15, 'Tags count toward this objective even after removal.')
      if (a.kind === 'rez' && ['ping', 'funhouse', 'virtual_service_agent'].includes(id))
        return plan(20, 'Give the Runner a tag while defending this server.')
    }
    if (mission === 'vault' || mission === 'clinic') {
      const site = x.server(v.mission.targets[0])
      if (site) {
        const need = barrier(x, site, Infinity).paid
        if (a.kind === 'credit' && money < need)
          return plan(7.9, 'Build a reserve to rez the ice protecting ' + site.label + '.')
        if (
          a.kind === 'draw' &&
          c.deck > 4 &&
          !c.hand.some((t) => spec(t).type === 'ice') &&
          site.ice.length < 3 &&
          money >= need
        )
          return plan(7.8, 'Find another layer for your protected server.')
        if (a.kind === 'rez' && attacked && attacked !== site && money - (spec(f)?.cost ?? 0) < need)
          return skip
      }
    }
  }
  const installed = roots.find(isAgenda)
  const location = installed && v.servers.find((s) => s.root.includes(installed))
  const line = installed && location && v.active === 'corp' && finishLine(x, location, installed, false)
  if (line && line.uid && a.card === line.uid && ['play', 'ability', 'rez'].includes(a.kind))
    return plan(29, 'Use this accelerator to finish the agenda before the Runner has another turn.')
  const scoreNow =
    !!installed &&
    left(installed) <= c.clicks &&
    left(installed) <= money + c.clicks - left(installed) + (counters(installed) ? 0 : incomeOnAdvance(x))
  const remoteAgenda = installed && v.servers.find((s) => s.root.includes(installed))
  const fullBudget = remoteAgenda ? barrier(x, remoteAgenda, Infinity).paid : 0
  // Public Trail is offered only after a successful run. If the agenda
  // will score now, its ice no longer needs a reserve. Prefer the tag
  // before the score, unless the points already win the game.
  if (
    hard && line && a.kind === 'play' && id === 'public_trail' &&
    installed?.id === 'orbital_superiority' && !r.tags &&
    c.points + (spec(installed).points ?? 0) < c.goal &&
    left(installed) < c.clicks && money >= 4 + Math.max(0, left(installed))
  )
    return plan(42, 'Give a tag before scoring Orbital Superiority, or make the Runner pay eight credits.')
  if (remoteAgenda) {
    // The legal rez quote includes modifiers such as Tread Lightly.
    const optionalCost =
      a.kind === 'rez' && !remoteAgenda.root.includes(f!) && !remoteAgenda.ice.includes(f!)
        ? Number(a.label.match(/· (\d+) cr/)?.[1] ?? spec(f).cost ?? 0)
        : a.kind === 'advance' && f !== installed
          ? 1
          : a.kind === 'expend'
            ? (spec(f).cost ?? 0)
            : a.kind === 'trash-resource'
              ? 2
              : a.kind === 'play' && ['public_trail', 'retribution'].includes(id)
                ? (spec(f).cost ?? 0)
                : 0
    if (optionalCost > 0 && money - optionalCost < fullBudget) return skip
  }
  if (f?.id) {
    const other = special(x, a, f)
    if (other) return other
  }
  switch (a.kind) {
    case 'credit':
      return plan(
        money < fullBudget
          ? 7.2
          : money < 3
            ? 6.8
            : money < 5
              ? 5
              : money < reserve
                ? fortress(x)
                  ? 3
                  : 3.3
                : 0.8,
        'Ice only protects your agenda if you can pay its rez cost.',
      )
    case 'draw':
      if (hard && has(roots, 'anoetic_void') && c.deck > 3 && c.hand.length < c.handSize) {
        const spare = c.hand.filter((t) => !isAgenda(t)).length
        if (remoteAgenda && has(remoteAgenda.root, 'anoetic_void') && money >= fullBudget && spare < 2)
          return plan(10, 'Draw to pay for Anoetic Void without putting an agenda in Archives.')
        if (money >= 5 && spare < 4)
          return plan(7, 'Four spare cards let Anoetic Void stop two runs through the same ice.')
      }
      if (x.m.corpStyle?.horizontal && c.deck >= 4 && c.hand.length <= c.handSize && money >= 4)
        return plan(6, 'Look for the tools to turn established remotes into a score.')
      return plan(
        !c.deck
          ? -100
          : !installed && !c.hand.some(isAgenda) && c.hand.length < c.handSize
            ? fortress(x)
              ? 2.6
              : 4.7
            : c.hand.length < 3
              ? 3.8
              : money >= reserve && c.deck > 6
                ? 1.4
                : 0,
        'Look for the next agenda or another way to protect it.',
      )
    case 'score':
      return plan(40, 'This agenda is ready. Scoring it costs no click.')
    case 'advance': {
      if (!f) return skip
      if (isAgenda(f)) {
        // Avoid identifying a facedown agenda when the following turn already
        // has enough clicks to score, including a possible Seamless Launch.
        const nextTurn = 3 + (easy ? 0 : bonusAdvance(x))
        if (left(f) <= 0 || (x.m.installedAgenda && left(f) <= nextTurn && !scoreNow)) return skip
        if (scoreNow && x.m.installedAgenda) return plan(27, 'Finish scoring before the Runner gets a turn.')
        if (
          !scoreNow &&
          remoteAgenda &&
          !barrier(x, remoteAgenda, money - 1 + (counters(f) ? 0 : incomeOnAdvance(x))).tax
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
    case 'rez':
      if (cover(x) && v.servers.some((s) => fresh(x, s) && s.root.includes(f!))) return skip
      if (spec(f)?.type === 'ice') {
        const s = x.server(v.run?.server)
        if (remoteAgenda && s !== remoteAgenda && money - (spec(f).cost ?? 0) < fullBudget) return skip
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
      if (v.run && x.server(v.run.server)?.root.includes(f!) && spec(f)?.type === 'upgrade')
        return plan(10, 'Rez the upgrade before the Runner reaches this server.')
      return skip
    case 'ability':
      if (id === 'regolith_mining_license')
        return plan(
          money < Math.max(fullBudget, reserve) ? 8.4 : money < 16 ? 3.6 : 0.9,
          'Taking three credits from the mine is more efficient than a basic credit action.',
        )
      if (id === 'nico_campaign') return plan(9, 'Collect credits before your turn begins.')
      return skip
    case 'expend':
      return id === 'tree_line' &&
        v.servers.some((s) => s.ice.some((i) => i.id === 'pharos' && counters(i) < 3))
        ? plan(9, 'Reach three advancements on Pharos with a single click.')
        : skip
    case 'purge':
      return plan(
        hard &&
          counters(
            v.rig.find((c) => c.id === 'conduit'),
            'virus',
          ) >= 3 &&
          !installed
          ? 7.6
          : 0,
        'Purge virus counters to reduce the number of R&D cards the Runner can access.',
      )
    case 'trash-resource':
      return plan(hard && money > 5 ? 5.2 : 0, 'Remove the Runner’s income while they are tagged.')
    case 'play':
      if (a.server && f) return corpInstall(x, x.server(a.server) ?? defaultServer, f)
      switch (id) {
        case 'seamless_launch':
          return installed && !x.m.installedAgenda && left(installed) >= 2
            ? plan(22, 'Two advancements in one click can let you score before another run.')
            : skip
        case 'hedge_fund':
        case 'hansei_review':
        case 'government_subsidy':
        case 'predictive_planogram':
          // Hansei trashes from HQ after the operation leaves it. An empty
          // HQ is fine, but a forced agenda discard invites an Archives steal.
          if (hard && id === 'hansei_review' && c.hand.length > 1 && c.hand.every((t) => t.uid === f?.uid || isAgenda(t)))
            return skip
          return plan(money < 12 ? 9 : 4.5, 'Use this operation to fund ice and advancements.')
        case 'retribution':
          return plan(v.rig.length ? 10 : 0, 'Trash a key part of the Runner’s rig while they are tagged.')
        case 'public_trail':
          if (hard && !r.tags && c.identity.id === 'nbn_reality_plus') {
            // With a reserve, either outcome hurts. At four credits the
            // identity's first-tag payout can fund an immediate Retribution.
            const followUp = c.clicks >= 2 && has(c.hand, 'retribution') &&
              v.rig.some((t) => ['program', 'hardware'].includes(spec(t)?.type))
            return plan(
              money >= 8 || followUp ? 10 : 0,
              'Force an eight-credit payment or earn a tag and a Reality Plus payout.',
            )
          }
          return plan(
            money > 4 && !r.tags && (has(c.hand, 'retribution') || installed?.id === 'orbital_superiority')
              ? 10
              : 0,
            'A tag can enable a follow-up attack on the Runner or their rig.',
          )
        case 'neurospike':
          return plan(x.m.success ? 18 : -20, 'Use the agenda you just scored to deal net damage.')
        default:
          return skip
      }
    default:
      return skip
  }
}
