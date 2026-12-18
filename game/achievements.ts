import { animatedCards, cardAnimations, isAnimatedCard, type CardAnimation, type CardAnimations } from './cardAnimations.ts'
import { cards } from './catalog.ts'
import { boardEvents } from './engine/logWindow.ts'
import { playOwner } from './engine/recordedLinks.ts'
import { visitRig } from './engine/visitRig.ts'
import type { WinCondition } from './outcomes.ts'
import type { Match, PracticeMatch } from './server/model.ts'
import type { Frame, Side, View } from './types.ts'

// Stable reward IDs are private. A match publishes only equipped designs.
const centrals = ['hq', 'rd', 'archives']
type Play = {
  before: View; grip: number; credits: number; lastClick: boolean; secondFund: boolean
}
type RewardMatch = PracticeMatch & Pick<Match, 'hedgeTurns' | 'responseTurns' | 'diveSteals' | 'revision' | 'runId'>
type Goal = { id: string; title: string; description: string } & (
  { met: (play: Play) => boolean } |
  { win: WinCondition; qualifies?: (result: View, match: RewardMatch) => boolean } |
  { sabotageRD: true; finish: WinCondition; reminder: string }
)

function fullPalette(view: View) {
  const missing = new Set(['anarch', 'criminal', 'shaper'])
  visitRig(view, card => {
    if (card.id && !card.facedown) missing.delete(cards[card.id].faction)
  })
  return !missing.size
}

export const winReminder = 'Win the same match in Skirmish or multiplayer.'

export const animationGoals = {
  'High cards': {
    id: 'full_house', title: 'Full house',
    description: 'Run HQ, R&D and Archives successfully in one turn. Then play {card} that turn with exactly 2 agendas in your score area.',
    met: ({ before }) => before.runner.scored.length === 2 && centrals.every(id => before.centralRuns?.includes(id)),
  },
  'Chip toss': {
    id: 'all_in', title: 'All in',
    description: 'Play {card} on your last click with exactly 5 credits and no other cards in your grip.',
    met: play => play.grip === 1 && play.lastClick && play.credits === 5,
  },
  'Bull market': {
    id: 'bull_run', title: 'Bull run',
    description: 'Play {card} twice in one turn. Trail by at least 3 agenda points on the second play.',
    met: ({ secondFund, before }) => secondFund && before.runner.points - before.corp.points >= 3,
  },
  'Vault lock': {
    id: 'triple_lock', title: 'Triple lock',
    description: 'Play {card} with rezzed ice protecting HQ, R&D and Archives.',
    met: ({ before }) => centrals.every(id => before.servers.some(s => s.id === id && s.ice.some(ice => ice.rezzed))),
  },
  'Molten core': {
    id: 'rock_bottom', title: 'Rock bottom',
    description: 'Win a Skirmish or multiplayer match by removing the last counter from {card}.',
    win: 'superdeep_borehole',
  },
  'Carrion wings': {
    id: 'junk_bonds', title: 'Junk bonds',
    description: 'Play {card} with exactly 7 credits and at least 2 bad publicity.',
    met: ({ before, credits }) => credits === 7 && (before.corp.badPub ?? 0) >= 2,
  },
  'Spray paint': {
    id: 'full_palette', title: 'Full palette',
    description: 'Play {card} on your last click with Anarch, Criminal and Shaper cards installed faceup.',
    met: ({ before, lastClick }) => lastClick && fullPalette(before),
  },
  'Picket line': {
    id: 'nothing_to_lose', title: 'Nothing to lose',
    description: 'Play {card} while tagged with no other cards in your grip.',
    met: ({ before, grip }) => grip === 1 && (before.runner.tags ?? 0) > 0,
  },
  Switchblade: {
    id: 'hat_trick', title: 'Hat trick',
    description: 'Win a Skirmish or multiplayer match by scoring your third assassination agenda with {card}.',
    win: 'jeitinho',
  },
  'Polar night': {
    id: 'cold_calculation', title: 'Cold calculation',
    description: 'In Skirmish or multiplayer, flatline the Runner with {card} for exactly 1 more damage than cards in their grip.',
    win: 'flatline',
    qualifies: ({ flatline }) => flatline?.kind === 'damage' && flatline.source === 'end_of_the_line' &&
      flatline.amount === flatline.grip + 1,
  },
  'Shattered glass': {
    id: 'burn_after_reading', title: 'Burn after reading',
    description: 'Trash at least 1 card from R&D with {card}’s sabotage. Win the same Skirmish or multiplayer match by exhausting R&D.',
    sabotageRD: true, finish: 'exhaustion', reminder: 'Win by exhausting R&D to unlock',
  },
  'Blast radius': {
    id: 'no_refunds', title: 'No refunds',
    description: 'In Skirmish or multiplayer, make the Runner pay 8 credits to stop {card}, then flatline them with it that turn.',
    win: 'flatline',
    qualifies: ({ flatline, active, turn }, match) => flatline?.kind === 'damage' && flatline.source === 'measured_response' &&
      active === 'corp' && match.responseTurns?.at(-1)?.turn === turn,
  },
  Undertow: {
    id: 'double_dip', title: 'Double dip',
    description: 'In Skirmish or multiplayer, steal 2 agendas with one play of {card} and win on the second steal.',
    win: 'points',
    qualifies: (result, match) => {
      const at = result.agendaWin?.at
      if (at === undefined) return result.agendaWin?.deepDive === 2
      const play = playOwner(result, at, 'deep_dive')
      return play !== undefined && !!match.diveSteals?.some(s => s.playAt === play)
    },
  },
  'Kinetic strike': {
    id: 'ground_control', title: 'Ground control',
    description: 'In Skirmish or multiplayer, flatline the Runner by scoring {card} when they need just 1 more agenda point to win.',
    win: 'flatline',
    qualifies: ({ flatline, runner }) => flatline?.kind === 'damage' && flatline.source === 'orbital_superiority' &&
      runner.goal - runner.points === 1,
  },
} as const satisfies Record<CardAnimation, Goal>

export const animationAchievements = animatedCards.flatMap(card =>
  cardAnimations[card].map(design => ({ card, design, ...animationGoals[design] })))
export type AnimationAchievement = typeof animationAchievements[number]

// A qualifying move can survive many turns. At grant time require its
// specified finish on the same branch, even if the move fell out of the log.
export function qualifiesAtFinish(id: string, condition?: WinCondition) {
  const goal = animationAchievements.find(a => a.id === id)
  return !!goal && (!('finish' in goal) || goal.finish === condition)
}

export function eligibleAnimations(choices: CardAnimations, earned: readonly string[]): CardAnimations {
  return Object.fromEntries(animationAchievements.filter(a => choices[a.card] === a.design && earned.includes(a.id))
    .map(a => [a.card, a.design]))
}

// Ordinals are local to a viewer. Use the Runner's cursor even if the
// Corp answered a question during the access. Replaying a copy gives it
// a new play ordinal. Only an earlier steal by that exact play counts.
function recordDiveSteals(m: RewardMatch, runner: View, since?: number) {
  if (since === undefined || since === runner.logCount || m.seats.runner.owner === 'AI') return
  for (const e of runner.events ?? []) {
    if (e.kind !== 'steal' || e.side !== 'runner' || e.at <= since || e.at === runner.agendaWin?.at) continue
    const playAt = playOwner(runner, e.at, 'deep_dive')
    if (playAt !== undefined && !m.diveSteals?.some(s => s.playAt === playAt))
      (m.diveSteals ??= []).push({ playAt, rev: m.revision })
  }
}

// Only the writer evaluates new public plays. A later board can still carry
// the same event in its rolling log, with different balances and hand sizes.
export function earnedAchievements(m: RewardMatch, before: View, after: Frame,
  runnerSince = before.side === 'runner' ? before.logCount : undefined): Partial<Record<Side, string[]>> | undefined {
  if (m.runId === 'lessons' || m.lesson || m.chapter || m.puzzle || m.heist) return
  let earned: Partial<Record<Side, string[]>> | undefined
  const view = after[before.side]
  recordDiveSteals(m, after.runner, runnerSince)
  // Win conditions and damage receipts come from the rules. A matching
  // card on the board or in the historical log is insufficient.
  const side = view.winner
  if (side && !before.winner && m.seats[side].owner !== 'AI') {
    const wins = animationAchievements.filter(a =>
      'win' in a && a.win === view.winCondition && cards[a.card].side === side &&
      (!('qualifies' in a) || a.qualifies(after[side], m)))
    if (wins.length) earned = { [side]: wins.map(a => a.id) }
  }
  for (const e of boardEvents(before, view)) {
    // This receipt exists only after Measured Response's eight-credit
    // payment resolves, including when the Runner draws on other banks.
    if (e.kind === 'prevent' && e.id === 'measured_response' && e.side === 'runner' &&
        before.active === 'corp' && m.seats.corp.owner !== 'AI' && m.responseTurns?.at(-1)?.turn !== before.turn)
      (m.responseTurns ??= []).push({ turn: before.turn, rev: m.revision })
    if (e.kind === 'sabotage' && e.rd && e.source && isAnimatedCard(e.source) && m.seats.runner.owner !== 'AI') {
      for (const design of cardAnimations[e.source]) {
        const goal = animationGoals[design]
        if ('sabotageRD' in goal) {
          earned ??= {}
          ;(earned.runner ??= []).push(goal.id)
        }
      }
    }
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
      before, secondFund, credits: player.credits,
      grip: e.zone === 'hand' ? player.hand.length + Number(funding) : 0,
      lastClick: e.clickCost === 1 && player.clicks === (funding ? 0 : 1),
    }
    for (const design of cardAnimations[e.id]) {
      const goal = animationGoals[design]
      if ('met' in goal && goal.met(play)) {
        earned ??= {}
        ;(earned[e.side] ??= []).push(goal.id)
      }
    }
  }
  return earned
}
