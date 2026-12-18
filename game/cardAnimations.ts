// Public cosmetics, shared across printings. Omit a choice for the standard reveal.
export const cardAnimations = {
  sure_gamble: ['High cards', 'Chip toss'],
  hedge_fund: ['Bull market', 'Vault lock'],
} as const

export type AnimatedCard = keyof typeof cardAnimations
export type CardAnimation = typeof cardAnimations[AnimatedCard][number]
export type CardAnimations = { [Id in AnimatedCard]?: typeof cardAnimations[Id][number] }

export function isAnimatedCard(id: string): id is AnimatedCard {
  return Object.hasOwn(cardAnimations, id)
}
