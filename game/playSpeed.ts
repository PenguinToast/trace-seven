export const playSpeeds = ['relaxed', 'steady', 'quick'] as const
export type PlaySpeed = typeof playSpeeds[number]

// The same default applies to a fresh browser and a socket with no preference.
export function playSpeed(value: unknown): PlaySpeed {
  return playSpeeds.find(speed => speed === value) ?? 'steady'
}
