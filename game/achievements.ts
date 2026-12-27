import { animatedCards, cardAnimations, type CardAnimation, type CardAnimations } from './cardAnimations.ts'

// The server decides who earned an animation. The browser needs only
// the challenge text, optional reminders and the stable reward identifier.
type Goal = {
  id: string
  title: string
  description: string
  winReminder?: string
  reminder?: string
}

const winReminder = 'Win the same match in Skirmish or multiplayer.'

export const animationGoals = {
  'High cards': {
    id: 'full_house', title: 'Full house',
    description: 'Run HQ, R&D and Archives successfully in one turn. Then play {card} that turn with exactly 2 agendas in your score area.',
    winReminder,
  },
  'Chip toss': {
    id: 'all_in', title: 'All in',
    description: 'Play {card} on your last click with exactly 5 credits and no other cards in your grip.',
    winReminder,
  },
  'Bull market': {
    id: 'bull_run', title: 'Bull run',
    description: 'Play {card} twice in one turn. Trail by at least 3 agenda points on the second play.',
    winReminder,
  },
  'Vault lock': {
    id: 'triple_lock', title: 'Triple lock',
    description: 'Play {card} with rezzed ice protecting HQ, R&D and Archives.',
    winReminder,
  },
  'Molten core': {
    id: 'rock_bottom', title: 'Rock bottom',
    description: 'Win a Skirmish or multiplayer match by removing the last counter from {card}.',
  },
  'Carrion wings': {
    id: 'junk_bonds', title: 'Junk bonds',
    description: 'Play {card} with exactly 7 credits and at least 2 bad publicity.',
    winReminder,
  },
  'Spray paint': {
    id: 'full_palette', title: 'Full palette',
    description: 'Play {card} on your last click with Anarch, Criminal and Shaper cards installed faceup.',
    winReminder,
  },
  'Picket line': {
    id: 'nothing_to_lose', title: 'Nothing to lose',
    description: 'Play {card} while tagged with no other cards in your grip.',
    winReminder,
  },
  Switchblade: {
    id: 'hat_trick', title: 'Hat trick',
    description: 'Win a Skirmish or multiplayer match by scoring your third assassination agenda with {card}.',
  },
  'Polar night': {
    id: 'cold_calculation', title: 'Cold calculation',
    description: 'In Skirmish or multiplayer, flatline the Runner with {card} for exactly 1 more damage than cards in their grip.',
  },
  'Shattered glass': {
    id: 'burn_after_reading', title: 'Burn after reading',
    description: 'Trash at least 1 card from R&D with {card}’s sabotage. Win the same Skirmish or multiplayer match by exhausting R&D.',
    reminder: 'Win by exhausting R&D to unlock',
  },
  'Blast radius': {
    id: 'no_refunds', title: 'No refunds',
    description: 'In Skirmish or multiplayer, make the Runner pay 8 credits to stop {card}, then flatline them with it that turn.',
  },
  Undertow: {
    id: 'double_dip', title: 'Double dip',
    description: 'In Skirmish or multiplayer, steal 2 agendas with one play of {card} and win on the second steal.',
  },
  'Kinetic strike': {
    id: 'ground_control', title: 'Ground control',
    description: 'In Skirmish or multiplayer, flatline the Runner by scoring {card} when they need just 1 more agenda point to win.',
  },
} as const satisfies Record<CardAnimation, Goal>

export const animationAchievements = animatedCards.flatMap(card =>
  cardAnimations[card].map(design => ({ card, design, ...animationGoals[design] })))
export type AnimationAchievement = typeof animationAchievements[number]

export function eligibleAnimations(choices: CardAnimations, earned: readonly string[]): CardAnimations {
  return Object.fromEntries(animationAchievements.filter(a => choices[a.card] === a.design && earned.includes(a.id))
    .map(a => [a.card, a.design]))
}
