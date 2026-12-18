import { animatedCards, cardAnimations, isAnimatedCard, type CardAnimation, type CardAnimations } from './cardAnimations.ts'
import { boardEvents } from './engine/logWindow.ts'
import type { Match, PracticeMatch } from './server/model.ts'
import type { Frame, Side, View } from './types.ts'

// Stable reward IDs are private. A match publishes only equipped designs.
const centrals = ['hq', 'rd', 'archives']
type Play = {
  grip: number; credits: number; lastClick: boolean; secondFund: boolean
  runnerAgendas: number; runnerLead: number
  servers: View['servers']; centralRuns?: string[]
}
type Goal = { id: string; title: string; description: string; met: (play: Play) => boolean }
export const animationGoals = {
  'High cards': {
    id: 'full_house', title: 'Full house',
    description: 'Win after playing {card} with exactly 2 agendas in your score area. First make successful runs on HQ, R&D and Archives that turn.',
    met: play => play.runnerAgendas === 2 && centrals.every(id => play.centralRuns?.includes(id)),
  },
  'Chip toss': {
    id: 'all_in', title: 'All in',
    description: 'Win after playing {card} as the last card in your grip, on your last click, with exactly 5 credits.',
    met: play => play.grip === 1 && play.lastClick && play.credits === 5,
  },
  'Bull market': {
    id: 'bull_run', title: 'Bull run',
    description: 'Win after playing {card} twice in one turn. Be at least 3 agenda points behind on the second play.',
    met: play => play.secondFund && play.runnerLead >= 3,
  },
  'Vault lock': {
    id: 'triple_lock', title: 'Triple lock',
    description: 'Win after playing {card} with rezzed ice protecting HQ, R&D and Archives.',
    met: play => centrals.every(id => play.servers.some(s => s.id === id && s.ice.some(ice => ice.rezzed))),
  },
} as const satisfies Record<CardAnimation, Goal>

export const animationAchievements = animatedCards.flatMap(card =>
  cardAnimations[card].map(design => ({ card, design, ...animationGoals[design] })))
export type AnimationAchievement = typeof animationAchievements[number]

export function eligibleAnimations(choices: CardAnimations, earned: readonly string[]): CardAnimations {
  return Object.fromEntries(animationAchievements.filter(a => choices[a.card] === a.design && earned.includes(a.id))
    .map(a => [a.card, a.design]))
}

// Only the writer evaluates new public plays. A later board can still carry
// the same event in its rolling log, with different balances and hand sizes.
export function earnedAchievements(m: PracticeMatch & Pick<Match, 'hedgeTurns' | 'revision' | 'runId'>, before: View, after: Frame): Partial<Record<Side, string[]>> | undefined {
  if (m.runId === 'lessons' || m.lesson || m.chapter || m.puzzle || m.heist) return
  let earned: Partial<Record<Side, string[]>> | undefined
  for (const e of boardEvents(before, after[before.side])) {
    if (e.kind !== 'play' || !isAnimatedCard(e.id) || m.seats[e.side].owner === 'AI') continue
    const player = before[e.side]
    // With a separate funding choice the incoming card and click have
    // already left the hand and click pool before the cost is paid.
    const funding = !!before.funding && player.other.some(c => c.uid === e.uid)
    // Store the first play per turn so a rewind can discard only the
    // abandoned branch, even if the original play fell out of the log.
    const fund = e.id === 'hedge_fund' && e.side === 'corp'
    const secondFund = fund && m.hedgeTurns?.at(-1)?.turn === before.turn
    if (fund && !secondFund) (m.hedgeTurns ??= []).push({ turn: before.turn, rev: m.revision })
    const play = {
      secondFund, centralRuns: before.centralRuns,
      runnerAgendas: before.runner.scored.length, runnerLead: before.runner.points - before.corp.points,
      grip: e.zone === 'hand' ? player.hand.length + Number(funding) : 0,
      lastClick: e.clickCost === 1 && player.clicks === (funding ? 0 : 1),
      credits: player.credits, servers: before.servers,
    }
    for (const design of cardAnimations[e.id]) {
      const goal = animationGoals[design]
      if (goal.met(play)) {
        earned ??= {}
        ;(earned[e.side] ??= []).push(goal.id)
      }
    }
  }
  return earned
}
