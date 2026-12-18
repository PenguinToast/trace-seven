import { cards } from './catalog.ts'
import type { CardAnimations } from './cardAnimations.ts'
import type { CardBack } from './protocol.ts'

export const sleeveArt = {
  Koi: '/back-koi.webp',
  Orbit: '/back-orbit.webp',
  Skyhook: '/back-skyhook.webp',
  Vault: '/back-vault.webp',
  Headquarters: '/back-headquarters.webp',
  Laboratory: '/back-laboratory.webp',
} as const satisfies Record<Exclude<CardBack, 'Classic' | 'Trace'>, string>

// Only named artwork ships to clients. A portrait can also be the ID of
// a printed identity, independent of the player's match history.
export const illustrations = {
  Koi: [sleeveArt.Koi, 'center'],
  Orbit: [sleeveArt.Orbit, 'center'],
  Skyhook: ['/heist-art/site-skyhook.webp', '93% center'],
  Vault: ['/heist-art/site-vault.webp', '91% center'],
  Headquarters: ['/heist-art/site-headquarters.webp', '78% center'],
  Laboratory: ['/heist-art/site-lab.webp', '92% center'],
} as const
export const runnerPortraits = {
  Noise: '/portraits/noise.webp',
  'Gabriel Santiago': '/portraits/gabriel.webp',
  'Kate “Mac” McCaffrey': '/portraits/kate.webp',
  MaxX: '/portraits/maxx.webp',
  Andromeda: '/portraits/andromeda.webp',
  'Hayley Kaplan': '/portraits/hayley.webp',
} as const
export const corpPortraits = {
  'Caprice Nisei': '/portraits/caprice.webp',
  'Ash 2X3ZB9CY': '/portraits/ash.webp',
  'Elizabeth Mills': '/portraits/mills.webp',
  'Director Haas': '/portraits/haas.webp',
  'Jackson Howard': '/portraits/jackson.webp',
  'Chairman Hiro': '/portraits/hiro.webp',
} as const
export const characterPortraits = { ...runnerPortraits, ...corpPortraits }
export const isCharacterPortrait = (name: string): name is keyof typeof characterPortraits =>
  Object.hasOwn(characterPortraits, name)
export type Illustration = keyof typeof illustrations
export const isIllustration = (name: string): name is Illustration => Object.hasOwn(illustrations, name)

export const locationMats = {
  'New Angeles': '/playmats/new-angeles.webp',
  Heinlein: '/playmats/heinlein.webp',
  Mumbad: '/playmats/mumbad.webp',
  'Station One': '/playmats/station-one.webp',
} as const
export type LocationMat = keyof typeof locationMats
export const isLocationMat = (name: string): name is LocationMat => Object.hasOwn(locationMats, name)
export const locationThumb = (name: LocationMat) => locationMats[name].replace('.webp', '-small.webp')

export const banners = {
  ...locationMats,
  Dusk: '/heist-art/river-dusk-empty.webp',
  Dawn: '/heist-art/river-dawn-empty.webp',
  'The Underway': '/heist-art/underway.webp',
  'The Beanstalk': '/heist-art/beanstalk-empty.webp',
  Relay: '/heist-art/site-relay.webp',
  Headquarters: illustrations.Headquarters[0],
  Laboratory: illustrations.Laboratory[0],
  Safehouse: '/heist-art/safehouse-dawn.webp',
} as const
export type Banner = keyof typeof banners
export const playmats = { Default: '/cel-relay.webp', Plain: null, ...banners } as const
export type Playmat = keyof typeof playmats
export type ProfileArt = { portrait: string; banner: Banner }
export type Appearance = ProfileArt & { playmat: Playmat; cardBack: CardBack; cardAnimations: CardAnimations }

export const portraitCards = Object.values(cards).filter(c => c.type === 'identity')
const portraits = new Set([...Object.keys(characterPortraits), ...Object.keys(illustrations), ...portraitCards.map(c => c.id)])
export const isPortrait = (v: unknown): v is string => typeof v === 'string' && portraits.has(v)
export const isBanner = (v: unknown): v is Banner => typeof v === 'string' && Object.hasOwn(banners, v)
export const isPlaymat = (v: unknown): v is Playmat => typeof v === 'string' && Object.hasOwn(playmats, v)

// Also used to project saved account artwork into the visitor response.
export function profileArt(value: unknown): ProfileArt {
  const { portrait, banner } = (value ?? {}) as Partial<ProfileArt>
  return {
    portrait: isPortrait(portrait) ? portrait : 'Koi',
    banner: isBanner(banner) ? banner : 'Dusk',
  }
}
