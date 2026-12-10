import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { MissionSetup } from '../types.ts'
import { corpDeal, corpIce, fromDraw, guardPool, pairedGuard, profile } from './corp.ts'
import { archiveGuard, bossFor, divisionFor, relayGuards, warehouseGuards, type CorpPlan } from './plans.ts'
import { bonusProgram, rigFor } from './kits.ts'
import { landmarks, raid, urgentAudit, usesEquipment, usesRoster, type Central, type Heist } from './model.ts'
import { headquartersCredits, heistDeck, openingGrip, pinnedOpening, prepKit } from './rules.ts'
import { finaleBudget, responseFor } from './response.ts'
import { boardRaid, corpLanes, prizeId, prizeLane, systemId } from './physical.ts'
import { control } from './systems.ts'
import { commonIce, guardedPrize, raidGuard, reinforced } from './reinforcement.ts'

// Original defense packages for saved games from editions one and two.
const packages = [
  ['diviner', 'karuna', 'palisade'],
  ['whitespace', 'anemone', 'boto'],
  ['n_pot', 'anemone', 'palisade'],
]

const scoutSites = ['hq', 'rd'] as const
const defenseSites = [...scoutSites, 'archives'] as const

// Use the same private draw for the briefing and the actual installation.
// Only the entries earned by breaching a central may cross the wire.
function defenses(h: Heist, draw: Buffer): Record<Central, string | null> & { archives?: string } {
  const [gate, sentry, barrier] = packages[draw[0] % packages.length]
  if (h.security === 1) return { hq: null, rd: null }
  if (!h.edition) return { hq: barrier, rd: h.security === 3 ? gate : null }
  const enemy = fromDraw(draw, divisionFor(h))
  const wall = pairedGuard(h, enemy)
  if (wall) return { hq: wall, rd: wall }
  const pool = usesEquipment(h) ? corpIce(draw, h.corp ?? 'jinteki') : [gate, sentry, barrier, 'afshar', 'flyswatter']
  const first = pool.splice(draw[3] % pool.length, 1)[0]
  const second = h.security >= 3 ? pool[draw[4] % pool.length] : null
  const placement = draw[5] % 2 ? { hq: first, rd: second } : { hq: second, rd: first }
  const archives = archiveGuard(h, enemy)?.ice
  return archives ? { hq: null, rd: placement.rd, archives } : placement
}

export function scout(h: Heist, seed: string, sites: Central[]) {
  const placement = defenses(h, createHash('sha256').update(seed).digest())
  const scouts = { ...h.scouts }
  for (const site of sites) scouts[site] = placement[site]
  return scouts
}

export function report(h: Heist, seed: string, sites: Central[]): {
  scouts: NonNullable<Heist['scouts']>
  dossier?: Heist['dossier']
  response?: Heist['response']
} {
  const scouts = scout(h, seed, sites)
  if (!usesEquipment(h)) return { scouts }
  const { plan, ice } = profile(seed, divisionFor(h))
  const dossier = { ...h.dossier }
  if (sites.includes('hq')) dossier.plan = plan
  if (sites.includes('rd')) dossier.ice = ice
  const watch = responseFor(h, sites)
  const response: Heist['response'] = watch?.triggered ? 2 :
    watch?.first ? h.response ?? (h.stage === 2 ? 'late' : 1) : undefined
  return { scouts, dossier, ...(response && { response }) }
}

function originalDeal(h: Heist, draw: Buffer) {
  const [gate, sentry, barrier] = packages[draw[0] % packages.length]
  const base = library['spar-jinteki']
  const cards = { ...base.cards }
  for (const old of ['diviner', 'karuna', 'palisade', 'semak_samun', 'n_pot']) delete cards[old]
  const corp: Deck = {
    name: 'Jinteki', side: 'corp', format: 'open', identity: base.identity,
    cards: { ...cards, [gate]: 3, [sentry]: 3, [barrier]: 3, flyswatter: 3, afshar: 3 },
  }
  const remote = { id: 'remote1', ice: [sentry], root: [draw[h.stage] % 2 ? 'urtica_cipher' : 'regolith_mining_license'] }
  return { corp, remote, guards: { barrier, 'code gate': gate, sentry } }
}

// These installed agendas come from the shared Corp deck. The Corp can
// advance, score or overwrite them normally.
const raidAgenda: Record<CorpPlan, string> = {
  recall: 'regenesis', broadcast: 'stoke_the_embers', seizure: 'offworld_office', assembly: 'lightning_laboratory',
  assets: 'let_them_dream', damage: 'offworld_office', rush: 'longevity_serum',
  blackout: 'offworld_office', paywall: 'artificial_cryptocrash',
  demolition: 'azef_protocol', fortress: 'kimberlite_field',
  skunkworks: 'architect_deployment_test', overwrite: 'ontological_dependence',
}

export function heistDeal(h: Heist, seed: string) {
  const draw = createHash('sha256').update(seed).digest()
  const { corp, remote, guards } = usesEquipment(h) ? corpDeal(h, draw) : originalDeal(h, draw)
  const program = bonusProgram(h)
  const { rig, ...prep } = prepKit(h)
  const relay = (h.edition ?? 1) >= 6 && h.job === 'relay'
  const lanes = relay ? relayGuards(fromDraw(draw, divisionFor(h)).ice) :
    h.job === 'warehouse' ? { ...warehouseGuards(h.edition, corp.identity), archives: 'sentry' as const } : undefined
  // The Dockworker knows the Archives route. HQ's breaker covers both.
  const archives = raid(h)?.contract === 'dockworker' ? lanes!.hq : lanes?.archives ?? 'sentry'
  const placement = defenses(h, draw)
  const setup: MissionSetup = h.job === 'hq' ? {
    runner: { hand: openingGrip(h), ...(h.edition && { credits: headquartersCredits(h) }) },
    ...(usesEquipment(h) && { rig: rigFor(h) }),
    ...(program && { rigPower: { [program]: 2 } }),
    servers: [
      ...defenseSites.flatMap(id => placement[id] ? [{ id, ice: [placement[id]] }] : []),
      ...(usesEquipment(h) ? [remote] : []),
    ],
  } : {
    runner: prep, rig,
    ...(usesRoster(h) && { heistIntel: {
      profile: fromDraw(draw, divisionFor(h)), guards: placement,
      known: scoutSites.filter(id => h.scouts?.[id] !== undefined),
    } }),
    corp: { credits: 9 },
    servers: [
      { id: 'hq', ice: [guards[lanes?.hq ?? 'barrier']] },
      { id: 'rd', ice: [guards[lanes?.rd ?? 'code gate']] },
      { id: 'archives', ice: [guards[archives]] },
      remote,
    ],
  }
  if (pinnedOpening(h)) setup.runner!.keepPreset = true
  const site = raid(h)
  const guard = raidGuard(h, site)
  const hidden = (h.edition ?? 0) >= 13 && guardedPrize(site)
  if (hidden) {
    // Deal independently from the public route and the finale's specialist.
    // The Corp must pay the printed rez cost at the normal window.
    const pool = guardPool(commonIce[h.corp ?? 'jinteki'])
    const outer = pool[draw[12 + h.stage] % pool.length]
    // The Vault and each district landmark keep their specialist inside.
    const fortified = h.job === 'vault' || landmarks.some(job => job === h.job)
    remote.ice = fortified ? [...remote.ice, outer] : [outer]
  } else if (guard) {
    remote.ice = [guard.id ?? commonIce.jinteki[guard.type]]
    // Reserve three of the nine starting credits for the guard. Keep
    // the introductory Warehouse's existing budget for both centrals.
    const intro = h.attempt === 1 && h.job === 'warehouse'
    setup.corp = { credits: intro ? 9 : 6, readyIce: 'remote1' }
  } else if ((h.edition ?? 1) >= 9 && (h.edition ?? 1) < 13 && h.attempt === 1 && h.job === 'warehouse') {
    // Even after both central guards rez, the first push asks the
    // Runner to read and pay for a real third encounter.
    remote.ice = [commonIce[h.corp ?? 'jinteki']['code gate']]
    setup.corp = { ...setup.corp, readyIce: 'remote1' }
  }
  if (h.job === 'hq') {
    for (const lane of scoutSites) {
      const guard = reinforced(h, lane)
      if (guard && !setup.servers!.some(s => s.id === lane && s.ice?.length))
        setup.servers!.push({ id: lane, ice: [guard.id] })
    }
  }
  if (h.job === 'evidence' && setup.heistIntel) {
    setup.servers!.push({
      id: 'remote2', root: remote.root, ice: [h.corp === 'hb' ? guards.barrier : guards.sentry],
    })
    remote.root = [raidAgenda[setup.heistIntel.profile.plan]]
    // Earlier urgent projects prepaid a visible guard.
    if ((h.edition ?? 0) < 13 && urgentAudit(h, raid(h))) setup.corp = { credits: 5, readyIce: 'remote1' }
  }
  if (h.job === 'sluice' && setup.heistIntel) {
    // The cargo office offers a second way in if the Corp scores the system.
    const ice = guardPool(guards).find(id => !remote.ice.includes(id))!
    setup.servers!.push({ id: 'remote2', root: remote.root, ice: [ice] })
  }
  if (h.job === 'vault' && setup.heistIntel) {
    // Put the plan's asset or upgrade opposite a real scoring target.
    // Shuffle roots independently of the guards so the ice gives no tell.
    const roots = [remote.root, [raidAgenda[setup.heistIntel.profile.plan]]]
    if (draw[16 + h.stage] % 2) roots.reverse()
    // One of each guard is already on a central. Leave the prize's
    // second copy alone and take two different guards from the rest.
    const pool = guardPool(guards).filter(id => !remote.ice.includes(id))
    for (const [i, root] of roots.entries()) {
      const ice = pool.splice(draw[20 + 2 * h.stage + i] % pool.length, 1)
      setup.servers!.push({ id: 'remote' + (i + 2), root, ice })
    }
  }
  if (!guard && !hidden && h.job === 'relay' && h.corp === 'nbn') remote.ice.unshift('n_pot')
  const boss = bossFor(h)
  if (boss && h.job === 'hq') {
    corp.identity = boss.identity
    setup.corp = { readyIce: boss.ready }
    if (boss.scoredAgenda) setup.corp.scoredAgenda = boss.scoredAgenda
  }
  if ((h.edition ?? 1) >= 7 && h.job === 'hq') {
    setup.corp = { ...setup.corp, credits: finaleBudget(h) }
    const response = responseFor(h)
    if (response?.triggered) {
      const { target } = response
      let central = setup.servers!.find(s => s.id === target)
      if (!central) {
        central = { id: target, ice: [] }
        setup.servers!.push(central)
      }
      // Move the real card, including its rez status. The scouted guard
      // remains on the inside. The response never funds a second rez.
      if (boss?.ready === 'remote1') {
        setup.corp.readyIce = target
        setup.corp.readyIceIndex = central.ice!.length
      } else if (boss?.ready === target) setup.corp.readyIceIndex = 0
      central.ice!.push(remote.ice.pop()!)
    }
  }
  if (boardRaid(h)) {
    // Each scenario piece gets a physical copy outside the shuffled list.
    const active = control(h)
    setup.systemCards = [
      ...active.runner.map(id => ({ id: systemId(id, 'hardware'), lane: 'rig' })),
      ...active.corp.map((id, i) => ({ id: systemId(id, 'upgrade'), lane: corpLanes[i] })),
    ]
    const site = raid(h)
    if (site && !site.audit) {
      const lane = prizeLane(site)
      // A remote can contain only one agenda or asset. A contract's
      // upgrade shares the existing central without displacing anything.
      if (lane === 'remote1') remote.root = []
      setup.systemCards.push({ id: prizeId(site), lane })
    }
  }
  return { corp, runner: heistDeck(h), setup }
}
