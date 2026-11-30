import { cards, type Deck } from '../catalog.ts'
import type { Flow, Game, Piece } from '../engine/api.ts'
import type { Match } from '../engine/match.ts'
import { offers, type Heist, type Job, type Rule } from './model.ts'

export function heistDeck(h: Pick<Heist, 'signature' | 'loot'>): Deck {
  return {
    name: 'Smuggler’s kit', side: 'runner', format: 'open',
    identity: 'zahya_sadeghi_versatile_smuggler',
    cards: {
      sure_gamble: 3, vrcation: 2, clean_getaway: 3, mutual_favor: 3,
      creative_commission: 2, carpe_diem: 2, daily_casts: 3,
      carmen: 2, unity: 2, cleaver: 2,
      [h.signature]: 2, [h.loot[0] ?? 'side_hustle']: 2, [h.loot[1] ?? 'verbal_plasticity']: 2,
    },
  }
}

export const prepTurns = 4
export const openingGrip = (h: Heist) => [h.signature, ...h.loot.slice(-1)]

export function prepKit(h: Heist) {
  const first = h.attempt === 1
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
}

export class HeistRules {
  readonly job: Job
  readonly rule?: Rule
  private readonly rewards?: string[]
  private progress = 0
  private lastLabTurn = 0
  private pushing = false
  private bonus = false
  private readonly intel = new Set<string>()

  constructor(h: Heist) {
    this.job = h.job
    if (h.bonusCard) this.rewards = [...offers(h).slice(0, 2), h.bonusCard]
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
  breached(g: Game, server: string) {
    if (this.target(g.turn) !== server) return
    if (this.pushing) this.bonus = true
    else {
      this.progress++
      if (this.job === 'lab') this.lastLabTurn = g.turn
    }
  }
  // Decide after the whole action, including accesses and run-end triggers.
  *afterAction(g: Game): Flow {
    if (this.bonus) g.finish('runner', 'Bonus secured')
    if (this.progress < 2 || this.pushing) return
    if (this.rewards && (g.turn < prepTurns || g.runner.clicks > 0) &&
        g.servers.some(s => s.id === 'remote1')) {
      const [first, second, prize] = this.rewards.map(id => cards[id].title)
      const push = yield* g.choose('runner',
        `Leave with ${first} or ${second}. Risk both to add ${prize} to your choices. ` +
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
    return { job, progress, targets: target ? [target] : [], pushing, bonus, intel: privateView ? [...this.intel] : [] }
  }
}
