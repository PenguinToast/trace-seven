// Public cosmetics, shared across printings. Omit a choice for the standard reveal.
export const cardAnimations = {
  sure_gamble: ['High cards', 'Chip toss'],
  hedge_fund: ['Bull market', 'Vault lock'],
  superdeep_borehole: ['Molten core'],
  vulture_fund: ['Carrion wings'],
  creative_commission: ['Spray paint'],
  wildcat_strike: ['Picket line'],
  jeitinho: ['Switchblade'],
  end_of_the_line: ['Polar night'],
  chastushka: ['Shattered glass'],
  measured_response: ['Blast radius'],
  deep_dive: ['Undertow'],
  orbital_superiority: ['Kinetic strike'],
} as const

export type AnimatedCard = keyof typeof cardAnimations
export type CardAnimation = typeof cardAnimations[AnimatedCard][number]
export type CardAnimations = { [Id in AnimatedCard]?: typeof cardAnimations[Id][number] }

export function isAnimatedCard(id: string): id is AnimatedCard {
  return Object.hasOwn(cardAnimations, id)
}

export const animatedCards = Object.keys(cardAnimations) as AnimatedCard[]

function allowed(id: AnimatedCard, name: unknown) {
  return cardAnimations[id].some(design => design === name)
}

export function isCardAnimations(input: unknown): input is CardAnimations {
  return !!input && typeof input === 'object' && !Array.isArray(input) &&
    Object.entries(input).every(([id, name]) => isAnimatedCard(id) && allowed(id, name))
}

// Saved data and replay files may mention designs this version doesn't support.
// Read only public catalog keys, without consulting a deck or a game view.
export function sanitizeCardAnimations(input: unknown): CardAnimations {
  if (!input || typeof input !== 'object' || Array.isArray(input)) return {}
  const map = input as Record<string, unknown>
  return Object.fromEntries(animatedCards.filter(id => Object.hasOwn(map, id) && allowed(id, map[id]))
    .map(id => [id, map[id]]))
}
