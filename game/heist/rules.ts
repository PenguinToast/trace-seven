import { describe } from '../engine/actionTerms.ts'
import { raidChoices } from './playback.ts'
import { reply, mechanic, ask } from '../engine/effects.ts'
import * as L from '../engine/logMessages.ts'
import { ruleOrigin } from '../engine/logOrigin.ts'
import { cardName, labeled, msg, serverName as serverMessage, type Message } from '../engine/messages.ts'
import { heistCardIds, prizeId, prizeLane } from './physical.ts'
import type { MissionSetup, Side } from '../types.ts'
import { cards, type Deck } from '../catalog.ts'
import type { Flow, Game, ModifierObserver, Piece } from '../engine/api.ts'
import { central, centralIds } from '../engine/state.ts'
import { installsFaceup } from '../engine/pieces.ts'
import type { Match } from '../engine/match.ts'
import type { EventRef } from '../engine/transcript.ts'
import { corpPlans, type CorpPlan, type IceClass, type IntelSetup } from './plans.ts'
import { breakerSlot, breakersFor, gearFor, kitCards, kitFor, runnerFor, sideboardFor, type Loadout } from './kits.ts'
import { serverName, theftTarget, type Contact } from './contacts.ts'
import { Effects, type SystemView } from './effects.ts'
import { freightCredits, localLift } from './routes.ts'
import { systems } from './systems.ts'
import { breachRoutes, deadline, pushBy, raceRaid, raidGoal } from './timing.ts'
import { leadFor, offers, raid, automaticTheft, rules, urgentAudit, usesEquipment, usesRoster, type Central, type Heist, type Job, type Rule } from './model.ts'

export function heistDeck(h: Loadout): Deck {
  const runnerKit = runnerFor(h)
  return {
    name: runnerKit.name, side: 'runner', format: 'open',
    identity: runnerKit.identity,
    cards: h.edition ? kitCards(h) : {
      sure_gamble: 3, vrcation: 2, clean_getaway: 3, mutual_favor: 3,
      creative_commission: 2, carpe_diem: 2, daily_casts: 3,
      carmen: 2, unity: 2, cleaver: 2,
      [h.signature]: 2, [h.loot[0] ?? 'side_hustle']: 2, [h.loot[1] ?? 'verbal_plasticity']: 2,
    },
  }
}

export const prepCreditBonus = 2
export const safeExitCredits = 3
export const auditBadPub = 1
export const auditCredits = 9
export const headquartersCredits = (h: Heist) => h.sites
  ? 7 + safeExitCredits * h.sites.filter(s => s.result === 'off' || s.result === 'scored').length
    + (h.payload === 'sell' ? auditCredits : 0) + (localLift(h) ? freightCredits : 0)
  : 5 + (h.edition ? h.loot.length * prepCreditBonus : 0)

export const pinnedOpening = (h: Pick<Heist, 'edition'>) => (h.edition ?? 0) >= 14
export const opensWithBoomerang = (h: Heist) => !pinnedOpening(h) && (h.edition ?? 0) >= 9 && h.job === 'hq' && h.security === 1

export function openingGrip(h: Heist) {
  if (pinnedOpening(h)) return [leadFor(h), sideboardFor(h)[0]]
  const focus = h.focus ?? h.signature
  const pickup = h.edition === 2 && focus !== h.signature ? focus : h.loot.at(-1)
  const grip = h.sites ? [h.signature, ...h.loot] : pickup ? [h.signature, pickup] : [h.signature]
  // Draw from the existing three copies. Keep the sideboard pin last.
  if (opensWithBoomerang(h)) grip.push('boomerang')
  if (usesRoster(h)) grip.push(sideboardFor(h)[0])
  else if (h.edition && h.job === 'hq') grip.push(kitFor(h, focus).support[0])
  return grip
}

// Before Headquarters the Runner pays for each breaker on the table.
// Older editions also dealt the suggested breaker in the five-card opening.
export function raidBreaker(h: Heist) {
  const [wall, gate, killer] = runnerFor(h).breakers
  if (h.job === 'relay') return h.gear?.[0] ?? wall
  return h.job === 'warehouse' ? killer : h.job === 'lab' ? gate : wall
}

export function prepKit(h: Heist) {
  if (pinnedOpening(h)) {
    const credits = (h.edition ?? 0) < 15 ? 7 : h.job === 'warehouse' ? 5 : h.job === 'relay' ? 9 : 7
    return { credits, hand: openingGrip(h), rig: [] as string[] }
  }
  if ((h.edition ?? 0) >= 13) {
    const [wall, gate] = runnerFor(h).breakers
    const contact = raid(h)?.contract
    const gift = contact === 'courier' ? gate : contact === 'technician' ? wall : undefined
    const hand = openingGrip(h)
    for (const id of [raidBreaker(h), gift, 'mutual_favor', 'sure_gamble']) {
      if (id && !hand.includes(id) && hand.length < 5) hand.push(id)
    }
    return { credits: hand.includes('sure_gamble') ? 7 : 11, hand, rig: [] as string[] }
  }
  const first = h.attempt === 1
  if (usesRoster(h)) {
    const [fracter, decoder, killer] = runnerFor(h).breakers
    const [borrowed, missing] = h.job === 'lab' ? [decoder, fracter] : [fracter, decoder]
    const rig = first ? [killer, borrowed] : [h.job === 'relay' ? h.gear?.[0] ?? fracter : killer]
    const hand = [...openingGrip(h), 'sure_gamble', first ? missing : 'mutual_favor']
    // Contacts direct you to a third lane. Pull its breaker from the
    // ordinary deck. Paying to install it still competes with leaving safely.
    const contact = raid(h)?.contract
    const extra = contact === 'courier' ? decoder : contact === 'technician' ? fracter : undefined
    if (extra && !rig.includes(extra) && !hand.includes(extra)) {
      // On the second job the prior pickup already occupies the fifth slot.
      // Trade the guaranteed Gamble for the breaker, keeping Mutual Favor.
      if (hand.length === 5) hand[hand.indexOf('sure_gamble')] = extra
      else hand.push(extra)
    }
    return { credits: 7, hand, rig }
  }
  return {
    credits: 7,
    hand: [...openingGrip(h), 'sure_gamble', first ? 'carmen' : 'mutual_favor'],
    rig: first ? ['unity', 'cleaver'] : ['carmen'],
  }
}

export function probeHost(h: Heist) {
  if (!h.sites?.some(s => s.system === 'probe' && s.result === 'stolen' && !s.audit)) return
  if (h.job !== 'hq' && (h.edition ?? 0) >= 13) {
    const pin = sideboardFor(h)[0]
    return pinnedOpening(h) && breakerSlot(h, pin) ? pin : raidBreaker(h)
  }
  const equipped = h.job === 'hq' ? gearFor(h) : prepKit(h).rig
  return breakersFor(h).find(id => equipped.includes(id))
}

export type HeistView = {
  edition?: number
  job: Job
  contract?: Contact
  systemTarget?: { id: string; lane: string; status: 'installed' | 'stolen' | 'scored' | 'archives' | 'removed' | 'unknown' }
  boardCards?: true
  project?: 'remote1' | 'archives' | 'stolen' | 'scored' | 'unknown'
  projectAdvancement?: number
  payload?: Heist['payload']
  systems?: SystemView
  progress: number
  targets: string[]
  pushing: boolean
  pushDeadline?: number
  bonus: boolean
  intel: string[]
  scouted?: Central[]
  centralRuns?: string[]
  plan?: CorpPlan
  ice?: IceClass
  scouts?: Heist['scouts']
}

type RaidChoice = { g: Game; raid: HeistRules }

export class HeistRules {
  readonly job: Job
  readonly effects?: Effects
  readonly rule?: Rule
  private readonly setup?: IntelSetup
  private readonly reports: Pick<HeistView, 'plan' | 'ice' | 'scouts'> = {}
  private readonly site?: ReturnType<typeof raid>
  private readonly rewards?: { cards: string[]; credits: number }
  private progress = 0
  private lastLabTurn = 0
  private firstBreach?: string
  private archivesHit = false
  private pushing = false
  private pushDeadline?: number
  private bonus = false
  private readonly edition?: number
  private readonly urgent: boolean
  private boardCards = false
  private target?: Piece
  private targetStatus?: NonNullable<HeistView['systemTarget']>['status']
  private project?: Piece
  private projectStatus?: HeistView['project']
  private payload?: Heist['payload']
  private readonly intel = new Set<string>()
  private readonly tracksCentralRuns: boolean
  private readonly scouted?: Set<Central>

  constructor(h: Heist, setup?: IntelSetup) {
    this.job = h.job
    this.tracksCentralRuns = h.job === 'hq' && [h.signature, ...h.loot].some(id => kitFor(h, id)?.tracksCentralRuns)
    if (h.sites) this.effects = new Effects(h, probeHost(h))
    if (!automaticTheft(h)) this.site = raid(h)
    this.edition = h.edition
    this.urgent = urgentAudit(h, this.site)
    if (usesRoster(h) && h.job === 'hq' && h.dossier?.plan) this.reports.plan = h.dossier.plan
    this.setup = setup
    if (setup) for (const server of setup.known) this.learn(server)
    if ((usesEquipment(h) || (h.edition === 2 && h.security >= 2)) && h.job !== 'hq') this.scouted = new Set()
    if (h.bonusCard) this.rewards = {
      cards: [...offers(h).slice(0, 2), h.bonusCard],
      credits: h.edition ? prepCreditBonus : 0,
    }
    if (!h.sites && h.job === 'hq' && h.security >= 2) this.rule = h.rule
  }
  placeSystems(g: Match, entries: NonNullable<MissionSetup['systemCards']>, create: (id: string, side: Side) => Piece) {
    this.boardCards = true
    const pieces = new Map<string, Piece>()
    for (const { id, lane } of entries) {
      if (!heistCardIds.has(id) || pieces.has(id)) throw Error('Invalid system card')
      const spec = cards[id]
      const p = create(id, spec.side)
      p.installed = 0
      // Prize agendas and Runner hardware start faceup. An upgrade is
      // public only while rezzed, just like a normally installed upgrade.
      if (spec.type === 'upgrade') p.rezzed = true
      else p.faceup = spec.type === 'agenda' || installsFaceup(p)
      if (lane === 'rig' && spec.type === 'hardware') g.rig.push(p)
      else {
        const server = g.servers.find(s => s.id === lane)
        if (!server || spec.side !== 'corp' || (spec.type === 'agenda' &&
            (central(lane) || server.root.some(c => c.card.type !== 'upgrade'))))
          throw Error('Invalid system location')
        p.server = lane
        server.root.push(p)
      }
      pieces.set(id, p)
    }
    this.effects?.bind(pieces, g)
    if (this.site && !this.site.audit) {
      this.target = pieces.get(prizeId(this.site))
      if (!this.target || this.target.server !== prizeLane(this.site)) throw Error('Missing raid system')
      this.targetStatus = 'installed'
    }
  }
  beginRaid(g: Game) {
    if (!this.site?.audit) return
    this.project = g.servers.find(s => s.id === 'remote1')?.root.find(p => p.card.type === 'agenda')
    if (!this.project) throw Error('Missing Audit agenda')
    if (this.urgent) this.project.counters.advancement = 2
    this.projectStatus = 'remote1'
  }
  // Hidden-zone moves replace card handles. Follow the physical copy without
  // revealing its title or reporting its location after the trail goes cold.
  moved(p: Piece) {
    if (p === this.target && this.targetStatus !== 'stolen' && this.targetStatus !== 'scored') {
      const discarded = p.zone === 'discard' && (p.faceup || this.targetStatus === 'installed')
      this.targetStatus = discarded ? (p.card.type === 'agenda' ? 'archives' : 'removed') : 'unknown'
    }
    if (p !== this.project || this.projectStatus === 'stolen' || this.projectStatus === 'scored') return
    this.projectStatus = p.zone === 'discard' && (p.faceup || this.projectStatus === 'remote1')
      ? 'archives' : 'unknown'
  }
  agenda(g: Game, p: Piece, score: boolean) {
    if (p === this.target && this.targetStatus !== 'stolen' && this.targetStatus !== 'scored') {
      this.targetStatus = score ? 'scored' : 'stolen'
      this.bonus = !score
    }
    if (p !== this.project || this.projectStatus === 'stolen' || this.projectStatus === 'scored') return
    this.projectStatus = score ? 'scored' : 'stolen'
    g.log(L.line(score ? 'corp' : 'runner', 'score', L.msg(score ? 'Corp scores the Audit agenda' : 'Runner steals the Audit agenda')))
  }
  checkAudit(g: Game, scored: Piece, entry: EventRef) {
    if (this.projectStatus === 'scored' && this.pushing)
      g.finish('corp', 'projectScored', undefined, this.project === scored ? { entry } : undefined)
  }
  observe(p: Piece) {
    if (p.card.type === 'ice') this.intel.add(p.id)
  }
  observeBoard(g: Game) {
    for (const site of g.servers) for (const p of site.ice) if (p.rezzed) this.observe(p)
    for (const p of g.corp.discard) if (p.faceup) this.observe(p)
  }
  private missingCentrals() {
    // Only visits at this site count. A report carried over from the
    // previous job can be in this.reports even before the first run.
    return (['hq', 'rd'] as const).filter(id => !this.scouted?.has(id))
  }
  private targets(g: Game): string[] {
    if (this.job === 'hq' || (this.bonus && !this.boardCards)) return []
    if (this.projectStatus) {
      const project = this.projectStatus === 'archives' || this.projectStatus === 'remote1' ? [this.projectStatus] : []
      return [...this.missingCentrals(), ...project]
    }
    if (this.pushing) return this.job === 'evidence' ? this.missingCentrals() : [theftTarget(this.site?.contract)]
    if (this.progress >= raidGoal(this.job)) return []
    if (this.job === 'switchyard') return [...this.missingCentrals(), ...(this.archivesHit ? [] : ['archives'])]
    const next = breachRoutes[this.job]?.[this.progress]
    if (next) return next === 'remote' ? g.servers.map(s => s.id).filter(id => !central(id)) : [next]
    if (this.job === 'exchange') return ['hq', 'rd']
    if (this.job === 'vault') return g.servers.map(s => s.id).filter(id => !central(id) && id !== this.firstBreach)
    if (this.job === 'lab') return this.lastLabTurn === g.turn ? [] : ['rd']
    if (this.job === 'relay') return ['hq', 'rd'].filter(id => id !== this.firstBreach)
    if (this.job === 'evidence') {
      // Suggest servers based on public information only.
      return g.servers.filter(s => s.id === 'hq' || s.id === 'rd' || s.root.length ||
        (s.id === 'archives' && g.corp.discard.some(p => !p.faceup || p.card.type === 'agenda'))).map(s => s.id)
    }
    return []
  }
  accessed(server: string) {
    if (this.job === 'exchange' && (server === 'hq' || server === 'rd') && this.progress < raidGoal(this.job))
      this.progress++
  }
  collected(p?: Piece) {
    if (p && p === this.target && p.card.type === 'upgrade') {
      this.targetStatus = 'stolen'
      this.bonus = true
    }
    if (this.job === 'evidence' && !this.project && this.progress < 2) this.progress++
  }
  private learn(server: Central, g?: Game) {
    if (!this.setup || this.reports.scouts?.[server] !== undefined) return
    const { profile, guards } = this.setup
    if (server === 'hq') this.reports.plan = profile.plan
    else this.reports.ice = profile.ice
    // Replace, never mutate, guards already included in a projected frame.
    this.reports.scouts = { ...this.reports.scouts, [server]: guards[server] }
    if (g) {
      // Private log entries also set the Undo barrier.
      const clue = server === 'hq' ? L.msg(corpPlans[profile.plan].title) : L.join([L.msg('Main ice'), L.msg(profile.ice)])
      g.log(L.event(L.text('Scouted {server}', { server: L.msg(server === 'hq' ? 'HQ' : 'R&D') }), clue), 'runner')
    }
  }
  breached(g: Game, server: string) {
    if (server === 'hq' || server === 'rd') {
      this.scouted?.add(server)
      this.learn(server, g)
      if (this.project) this.progress = 2 - this.missingCentrals().length
    }
    if (this.job === 'switchyard') {
      if (server === 'archives') this.archivesHit = true
      this.progress = this.scouted!.size + Number(this.archivesHit)
      return
    }
    // Compare with the actual breach, even if access emptied the remote.
    if (breachRoutes[this.job]?.[this.progress] === 'remote') {
      if (!central(server)) this.progress++
      return
    }
    // A steal or trash can remove the remote during access. Credit the
    // actual breach even if the server no longer exists at this checkpoint.
    if (this.job === 'vault') {
      if (!central(server) && server !== this.firstBreach && this.progress < 2) {
        this.firstBreach = server
        this.progress++
      }
      return
    }
    if (this.job === 'exchange' || this.job === 'evidence' || !this.targets(g).includes(server)) return
    if (this.pushing) this.bonus = true
    else {
      if (this.job === 'relay') {
        if (g.active !== 'runner') return
        this.firstBreach = server
      }
      this.progress++
      if (this.job === 'lab') this.lastLabTurn = g.turn
    }
  }
  private evidenceBonus() {
    return this.job === 'evidence' && this.site && this.progress === 2 &&
      (this.project ? this.projectStatus === 'stolen' : !this.missingCentrals().length)
  }
  // A winning steal ends the game before the ordinary breach callback.
  // Older recordings awarded only the committed remote bonus at this point.
  winningBreach(g: Game) {
    if (this.job === 'hq') return
    if (this.boardCards && !this.project) return
    if (this.pushing && this.job !== 'evidence' && g.run?.flags['breaching:' + theftTarget(this.site?.contract)]) this.bonus = true
    if (!this.effects) return
    for (const central of ['hq', 'rd']) {
      if (g.run?.flags['breaching:' + central]) this.breached(g, central)
    }
    if (this.evidenceBonus()) {
      this.bonus = true
      if (this.project && !this.payload) {
        this.payload = 'publish'
        g.log(L.event(L.msg('Winning steal'), L.msg('Audit published')))
      }
    }
  }
  // Decide after the action or turn-start effects, including run-end triggers.
  *offerExit(g: Game): Flow {
    if (this.progress < raidGoal(this.job)) return
    // Closing the main objective ends a raid. There is no second mode,
    // extra clock, or payout for merely breaching an empty server.
    if (this.boardCards) {
      if (this.project && this.projectStatus === 'stolen') {
        this.bonus = true
        return yield* HeistRules.choosePayout({ g, raid: this })
      }
      g.finish('runner', this.bonus ? 'bonusSecured' : 'jobComplete')
      return
    }
    const evidence = this.job === 'evidence'
    // The Runner may already have both reports when they get the
    // second piece of evidence. A stolen system can now cost a guard.
    if ((this.edition ?? 0) >= 9 && !this.pushing && this.evidenceBonus() && !this.project && this.site) {
      return yield* HeistRules.chooseTheft({ g, raid: this })
    }
    if (this.evidenceBonus()) this.bonus = true
    if (this.bonus && this.project) return yield* HeistRules.choosePayout({ g, raid: this })
    if (this.bonus) g.finish('runner', 'bonusSecured')
    if (this.pushing) return
    const due = pushBy({ job: this.job, edition: this.edition }, g.turn)
    const target = theftTarget(this.site?.contract)
    if ((this.rewards || this.site) && (g.turn < due || g.runner.clicks > 0) &&
        this.projectStatus !== 'scored' && (evidence || g.servers.some(s => s.id === target))) {
      return yield* HeistRules.chooseExit({ g, raid: this })
    }
    g.finish('runner', 'jobComplete')
  }
  private destination() {
    if (this.project) return msg('the Audit agenda')
    if (this.job !== 'evidence') return serverMessage(serverName(theftTarget(this.site?.contract)))
    const missing = this.missingCentrals()
    return missing.length === 2 ? msg('HQ and R&D') : missing.length ? serverMessage(serverName(missing[0])) : msg('')
  }
  private exitOffer(g: Game) {
    const due = pushBy({ job: this.job, edition: this.edition }, g.turn)
    const destinationMessage = this.destination()
    let prompt: Message, label: Message
    if (this.site) {
      const system = systems[this.site.system]
      const loot = cards[this.site.loot]
      const systemName = msg(system.name)
      prompt = this.project
        ? msg('Disable {0} and take {1} plus {2} finale credits. Or steal the agenda by turn {3} to take the card and choose {4} credits or 1 bad publicity. Miss and you lose the card. The Corp keeps {5}. Flatline ends the heist.',
          systemName, cardName(loot), safeExitCredits, due, auditCredits, systemName)
        : msg('Disable {0} and take {1} plus {2} finale credits. Or forgo the cash and breach {3} by the end of turn {4} to take the card and the system. {5} Miss and you lose the card. The Corp keeps {6}. Flatline ends the heist.',
          systemName, cardName(loot), safeExitCredits, destinationMessage, due, system.boonMessage, systemName)
      label = msg('Risk it for {0}', this.project ? msg('the agenda') : systemName)
    } else {
      const [first, second, prize] = this.rewards!.cards.map(id => cards[id])
      prompt = this.rewards!.credits
        ? msg('Leave with {0} or {1} and {2} extra starting credits for the finale. Risk the card and credits to add {3} to your choices. Breach {4} by the end of turn {5}. Flatline ends the heist.',
          cardName(first), cardName(second), this.rewards!.credits, cardName(prize), destinationMessage, due)
        : msg('Leave with {0} or {1}. Risk both to add {2} to your choices. Breach {3} by the end of turn {4}. Flatline ends the heist.',
          cardName(first), cardName(second), cardName(prize), destinationMessage, due)
      label = msg('Risk it for {0}', cardName(prize))
    }
    return g.choose('runner', prompt, [
      { value: 'extract', mode: 'extract', ...labeled(raidChoices.extract) },
      { value: 'push', mode: 'push', ...labeled(label) },
    ])
  }
  private static readonly onPayout = reply(function* ({ g, raid }: RaidChoice, publish: number): Flow {
    raid.payload = publish ? 'publish' : 'sell'
    const entry = g.effect('audit', L.event(raidChoices[raid.payload]))
    g.finish('runner', 'bonusSecured', undefined, { entry })
  })
  private static readonly onTheft = reply(function* ({ g, raid }: RaidChoice, take: number): Flow {
    raid.bonus = !!take
    g.finish('runner', take ? 'bonusSecured' : 'jobComplete')
  })
  private static readonly onExit = reply(function* (
    { g, raid }: RaidChoice, push: number,
  ): Flow {
    if (push) {
      const due = pushBy({ job: raid.job, edition: raid.edition }, g.turn)
      const destinationMessage = raid.destination()
      raid.pushing = true
      if (raceRaid({ job: raid.job, edition: raid.edition })) raid.pushDeadline = due
      g.log(L.runner(L.msg('Runner commits to {0}', destinationMessage),
        !!raid.pushDeadline && L.msg('Lockdown after turn {0}', due)))
      return
    }
    g.finish('runner', 'jobComplete')
  })
  private static readonly chooseExit = ask({ choose: 'extract' },
    ({ g, raid }: RaidChoice) => raid.exitOffer(g), HeistRules.onExit)
  private static readonly choosePayout = ask({ choose: 'audit-reward' },
    ({ g, raid }: RaidChoice) => g.choose('runner', raid.boardCards
      ? msg('Choose the payout for the Audit agenda.') : msg('Audit secured. Choose your reward for Headquarters.'), [
      { value: 'sell', mode: 'sell', ...describe(msg('Sell · Start with {0} extra credits', auditCredits), {
        effect: msg('Sell'), detail: msg('Start with {0} extra credits', auditCredits),
      }) },
      { value: 'publish', mode: 'publish', ...describe(msg('Publish · Corp starts with 1 bad publicity'), {
        effect: msg('Publish'), detail: msg('Corp starts with {0} bad publicity', auditBadPub),
      }) },
    ]), HeistRules.onPayout)
  private static readonly chooseTheft = ask({ choose: 'report-reward' },
    ({ g, raid }: RaidChoice) => g.choose('runner', msg('Both breaches complete. Keep your loot and choose a payout.'), [
      { value: 'extract', mode: 'extract', ...labeled(raidChoices.extract) },
      { value: 'theft', mode: 'theft', ...labeled(msg('Steal {0}', cardName(cards[prizeId(raid.site!)]))) },
    ]), HeistRules.onTheft)
  rezDiscount(g: Game, target?: Piece, contribute?: ModifierObserver) {
    if (this.rule !== 'subsidy' || target?.card.type !== 'ice' || g.flags.iceRezzed) return 0
    contribute?.(target, -2, msg(rules.subsidy.title))
    return 2
  }
  *endTurn(g: Match): Flow {
    this.effects?.endTurn(g)
    if (this.job === 'evidence') return yield* HeistRules.extraction.resolve({ g, raid: this }, this.offerExit(g))
    this.finishTurn(g)
  }
  private static readonly extraction = mechanic('extraction', function* ({ g, raid }: { g: Match; raid: HeistRules }): Flow {
    raid.finishTurn(g)
  }, (child, state) => child.exit && state.raid === child.game.raid)
  private finishTurn(g: Match) {
    if (this.job === 'relay' && this.progress === 1) {
      this.progress = 0
      this.firstBreach = undefined
    }
    if (this.rule === 'surveillance' && !g.flags.success) {
      const entry = g.effect('gain', L.event(L.msg('Surveillance'), L.gain('corp', 2)), ruleOrigin('heist-surveillance'))
      g.gain('corp', 2, 'Surveillance', { at: entry, activation: 'system' })
    }
    const due = deadline({ job: this.job, edition: this.edition, pushDeadline: this.pushDeadline })
    if (due !== undefined && g.turn >= due) g.finish('corp', 'lockdown')
  }
  view(g: Match, privateView: boolean): HeistView {
    const { job, progress, pushing } = this
    const bonus = g.winner === 'runner' && this.bonus
    return {
      job, progress, targets: g.winner ? [] : this.targets(g), pushing, bonus,
      ...((this.edition ?? 0) >= 9 && { edition: this.edition }),
      ...(this.pushDeadline !== undefined && { pushDeadline: this.pushDeadline }),
      ...(this.site?.contract && { contract: this.site.contract }),
      ...(this.boardCards && { boardCards: true as const }),
      ...(this.target && this.site && this.targetStatus && {
        systemTarget: { id: prizeId(this.site), lane: prizeLane(this.site), status: this.targetStatus },
      }),
      ...(this.projectStatus && { project: this.projectStatus }),
      // Only the counters on the original, publicly tracked project are known.
      ...(this.projectStatus === 'remote1' && this.project?.counters.advancement &&
        { projectAdvancement: this.project.counters.advancement }),
      ...(this.payload && { payload: this.payload }),
      ...(this.effects && { systems: this.effects.view(g) }),
      ...(privateView && this.reports),
      ...(privateView && this.tracksCentralRuns && { centralRuns: centralIds.filter(id => g.flags['success:' + id]) }),
      intel: privateView ? [...this.intel] : [],
      ...(this.scouted ? { scouted: [...this.scouted] } : {}),
    }
  }
}
