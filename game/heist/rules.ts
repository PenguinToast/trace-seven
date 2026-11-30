import { cards, type Deck } from '../catalog.ts'
import type { Flow, Game, Piece } from '../engine/api.ts'
import type { Match } from '../engine/match.ts'
import { corpPlans, type CorpPlan, type IceClass, type IntelSetup } from './plans.ts'
import { kitCards, kits, runnerFor, sideboardFor, type Loadout } from './kits.ts'
import { offers, usesEquipment, type Central, type Heist, type Job, type Rule } from './model.ts'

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

export const prepTurns = 4
export const prepCreditBonus = 2
export const headquartersCredits = (h: Heist) => 5 + (h.edition ? h.loot.length * prepCreditBonus : 0)

export function openingGrip(h: Heist) {
  const focus = h.focus ?? h.signature
  const pickup = h.edition === 2 && focus !== h.signature ? focus : h.loot.at(-1)
  const grip = pickup ? [h.signature, pickup] : [h.signature]
  if (h.edition === 5) grip.push(sideboardFor(h)[0])
  else if (h.edition && h.job === 'hq') grip.push(kits[focus].support[0])
  return grip
}

export function prepKit(h: Heist) {
  const first = h.attempt === 1
  if (h.edition === 5) {
    const [fracter, decoder, killer] = runnerFor(h).breakers
    const [borrowed, missing] = h.job === 'lab' ? [decoder, fracter] : [fracter, decoder]
    return { credits: 7, hand: [...openingGrip(h), 'sure_gamble', first ? missing : 'mutual_favor'],
      rig: first ? [killer, borrowed] : [killer] }
  }
  return {
    credits: 7,
    hand: [...openingGrip(h), 'sure_gamble', first ? 'carmen' : 'mutual_favor'],
    rig: first ? ['unity', 'cleaver'] : ['carmen'],
  }
}

export type HeistView = {
  job: Job
  progress: number
  targets: string[]
  pushing: boolean
  bonus: boolean
  intel: string[]
  scouted?: Central[]
  plan?: CorpPlan
  ice?: IceClass
  scouts?: Heist['scouts']
}

export class HeistRules {
  readonly job: Job
  readonly rule?: Rule
  private readonly setup?: IntelSetup
  private readonly reports: Pick<HeistView, 'plan' | 'ice' | 'scouts'> = {}
  private readonly rewards?: { cards: string[]; credits: number }
  private progress = 0
  private lastLabTurn = 0
  private pushing = false
  private bonus = false
  private readonly intel = new Set<string>()
  private readonly scouted?: Set<Central>

  constructor(h: Heist, setup?: IntelSetup) {
    this.job = h.job
    if (h.edition === 5 && h.job === 'hq' && h.dossier?.plan) this.reports.plan = h.dossier.plan
    this.setup = setup
    if (setup) for (const server of setup.known) this.learn(server)
    if ((usesEquipment(h) || (h.edition === 2 && h.security >= 2)) && h.job !== 'hq') this.scouted = new Set()
    if (h.bonusCard) this.rewards = {
      cards: [...offers(h).slice(0, 2), h.bonusCard],
      credits: h.edition ? prepCreditBonus : 0,
    }
    if (h.job === 'hq' && h.security >= 2) this.rule = h.rule
  }
  observe(p: Piece) {
    if (p.card.type === 'ice') this.intel.add(p.id)
  }
  observeBoard(g: Game) {
    for (const site of g.servers) for (const p of site.ice) if (p.rezzed) this.observe(p)
    for (const p of g.corp.discard) if (p.faceup) this.observe(p)
  }
  private target(turn: number) {
    if (this.job === 'hq' || this.bonus) return
    if (this.pushing) return 'remote1'
    if (this.progress >= 2) return
    if (this.job === 'lab') return this.lastLabTurn === turn ? undefined : 'rd'
    return this.progress === 0 ? 'archives' : 'hq'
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
      const clue = server === 'hq' ? corpPlans[profile.plan].title : 'Main ice · ' + profile.ice
      g.log('Scouted ' + (server === 'hq' ? 'HQ' : 'R&D') + ' · ' + clue, 'runner')
    }
  }
  breached(g: Game, server: string) {
    if (server === 'hq' || server === 'rd') {
      this.scouted?.add(server)
      this.learn(server, g)
    }
    if (this.target(g.turn) !== server) return
    if (this.pushing) this.bonus = true
    else {
      this.progress++
      if (this.job === 'lab') this.lastLabTurn = g.turn
    }
  }
  // Decide after the action or turn-start effects, including run-end triggers.
  *offerExit(g: Game): Flow {
    if (this.bonus) g.finish('runner', 'Bonus secured')
    if (this.progress < 2 || this.pushing) return
    if (this.rewards && (g.turn < prepTurns || g.runner.clicks > 0) &&
        g.servers.some(s => s.id === 'remote1')) {
      const [first, second, prize] = this.rewards.cards.map(id => cards[id].title)
      const risk = this.rewards.credits
        ? `Leave with ${first} or ${second} and ${this.rewards.credits} extra starting credits for the finale. Risk the card and credits`
        : `Leave with ${first} or ${second}. Risk both`
      const push = yield* g.choose('runner',
        `${risk} to add ${prize} to your choices. ` +
        `Breach Server 1 by the end of turn ${prepTurns}. Flatline ends the heist.`,
        [
          { value: 'extract', mode: 'extract', label: 'Take the safe exit' },
          { value: 'push', mode: 'push', label: 'Risk it for ' + prize },
        ])
      if (push) {
        this.pushing = true
        g.log('Runner commits to Server 1')
        return
      }
    }
    g.finish('runner', 'Job complete')
  }
  rezDiscount(g: Game, target?: Piece) {
    return this.rule === 'subsidy' && target?.card.type === 'ice' && !g.flags.iceRezzed ? 2 : 0
  }
  endTurn(g: Game) {
    if (this.rule === 'surveillance' && !g.flags.success) {
      g.gain('corp', 2)
      g.log('Surveillance · Corp gains 2 credits')
    }
    if (this.job !== 'hq' && g.turn >= prepTurns) g.finish('corp', 'Lockdown')
  }
  view(g: Match, privateView: boolean): HeistView {
    const { job, progress, pushing } = this
    // A winning steal ends play immediately, before the breach can return.
    const bonus = g.winner === 'runner' && pushing &&
      (this.bonus || (g.reason === 'Agenda points' && !!g.run?.flags['breaching:remote1']))
    const target = g.winner ? undefined : this.target(g.turn)
    return {
      job, progress, targets: target ? [target] : [], pushing, bonus,
      ...(privateView && this.reports),
      intel: privateView ? [...this.intel] : [],
      ...(this.scouted ? { scouted: [...this.scouted] } : {}),
    }
  }
}
