import type { Deck } from '../catalog.ts'
import { substitutePlaysets } from './scoringLists.ts'

// Validate every substitution. These Runner lists stay out of normal play.
function runnerLists(swaps: string[][]): Record<string, Deck> {
  const extra: Record<string, Deck> = {}
  for (const [base, into, out] of swaps)
    extra[base + '-' + into] = substitutePlaysets(base, { [out]: into }, 'standard')
  return extra
}

const taggedRuns = [
  ['docklands', 'eru_ayase_pessoa', 'telework_contract'],
  ['adv-anarch', 'eru_ayase_pessoa', 'daily_casts'],
]

// Each route replaces the same kind of income slot in two different decks.
export function accessLists() {
  return runnerLists([
    ...taggedRuns,
    ['spar-shaper', 'beatriz_friere_gonzalez', 'telework_contract'],
    ['adv-shaper', 'beatriz_friere_gonzalez', 'daily_casts'],
  ])
}

// Move the same tag or recovery card across identities and economies.
export function damageLists() {
  return runnerLists([
    ['adv-anarch', 'trickster_taka', 'daily_casts'],
    ['adv-criminal', 'trickster_taka', 'daily_casts'],
    ['snowmelt', 'trickster_taka', 'daily_casts'],
    ['spar-anarch', 'trickster_taka', 'side_hustle'],
    ...taggedRuns,
    ['nightshift', 'rotary', 'docklands_pass'],
    ['spar-criminal', 'rotary', 'docklands_pass'],
    ['nightshift', 'friend_of_a_friend', 'telework_contract'],
    ['sidechannel', 'friend_of_a_friend', 'daily_casts'],
    ['adv-criminal', 'hannah_wheels_pilintra', 'daily_casts'],
    ['snowmelt', 'arruaceiras_crew', 'daily_casts'],
    ['spar-criminal', 'steelskin_scarring', 'vrcation'],
    ['spar-anarch', 'steelskin_scarring', 'creative_commission'],
  ])
}
