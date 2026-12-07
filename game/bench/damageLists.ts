import type { Deck } from '../catalog.ts'
import { substitutePlaysets } from './scoringLists.ts'

// Move the same tag or recovery card across identities and economies.
// Validate every substitution. These Runner lists stay out of normal play.
export function damageLists(): Record<string, Deck> {
  const extra: Record<string, Deck> = {}
  const swaps = [
    ['adv-anarch', 'trickster_taka', 'daily_casts'],
    ['adv-criminal', 'trickster_taka', 'daily_casts'],
    ['snowmelt', 'trickster_taka', 'daily_casts'],
    ['spar-anarch', 'trickster_taka', 'side_hustle'],
    ['docklands', 'eru_ayase_pessoa', 'telework_contract'],
    ['adv-anarch', 'eru_ayase_pessoa', 'daily_casts'],
    ['nightshift', 'rotary', 'docklands_pass'],
    ['spar-criminal', 'rotary', 'docklands_pass'],
    ['nightshift', 'friend_of_a_friend', 'telework_contract'],
    ['sidechannel', 'friend_of_a_friend', 'daily_casts'],
    ['adv-criminal', 'hannah_wheels_pilintra', 'daily_casts'],
    ['snowmelt', 'arruaceiras_crew', 'daily_casts'],
    ['spar-criminal', 'steelskin_scarring', 'vrcation'],
    ['spar-anarch', 'steelskin_scarring', 'creative_commission'],
  ]
  for (const [base, into, out] of swaps)
    extra[base + '-' + into] = substitutePlaysets(base, { [out]: into }, 'standard')
  return extra
}
