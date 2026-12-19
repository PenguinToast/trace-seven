import { createContext, useContext } from 'react'
import { defaultChoice, validChoice, type RuleChoice } from '../ruleChoice.ts'
import { local, stored } from './storage.ts'

export type SetupPreferences = {
  deckChoice?: RuleChoice
  // Explicit null checks each skirmish deck against its own rules.
  skirmishChoice?: RuleChoice | null
}

export function setupPreferences(data: SetupPreferences): SetupPreferences {
  return {
    deckChoice: validChoice(data.deckChoice, 'deck') ? data.deckChoice : undefined,
    skirmishChoice: data.skirmishChoice === null || validChoice(data.skirmishChoice, 'skirmish')
      ? data.skirmishChoice : undefined,
  }
}

export function guestChoices() {
  return setupPreferences({
    deckChoice: stored('deckChoice', undefined),
    // stored() normally treats a JSON null as a missing key.
    skirmishChoice: local.get('skirmishChoice') === 'null' ? null : stored('skirmishChoice', undefined),
  })
}

export const RuleChoices = createContext<{
  deckChoice: RuleChoice
  skirmishChoice?: RuleChoice | null
  setDeckChoice: (choice: RuleChoice) => void
  setSkirmishChoice: (choice: RuleChoice | null) => void
}>({ deckChoice: defaultChoice, setDeckChoice: () => {}, setSkirmishChoice: () => {} })

export const useRuleChoices = () => useContext(RuleChoices)
