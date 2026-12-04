import { landmarks, prepJobs, type Prep } from '../../heist/model.ts'
import { mediaUrl } from '../../mediaUrl.ts'
import type { cast, illustrations } from '../../story/script.ts'
import type { HomeMode } from '../homeActivity.ts'

// Staging and rendering use the same inventory. In the browser, mediaUrl
// resolves each complete filename to the release's immutable object.
const cel = (name: string) => mediaUrl('/cel-' + name + '.webp')
const home = (name: string, painting = mediaUrl('/home-art/' + name + '.webp')) => ({
  painting, tile: mediaUrl('/home-art/' + name + '-tile.webp'),
})
export type HomeScene = HomeMode | 'welcome'
export const homeArt = {
  welcome: { painting: mediaUrl('/home-art/welcome.webp'), tile: undefined },
  camp: home('campaign', cel('cover')),
  practice: home('skirmish'),
  lobby: home('multiplayer'),
  heist: home('heist'),
  puzzles: home('puzzles'),
} satisfies Record<HomeScene, { painting: string; tile?: string }>

// Only request these backgrounds for animated scenes. The original
// paintings also serve as the loading, offline and reduced-motion frames.
export const behind = {
  viaduct: mediaUrl('/home-art/viaduct.webp'), cirrus: mediaUrl('/home-art/cirrus.webp'),
  jade: mediaUrl('/home-art/heist-clouds.webp'), storm: cel('storm-clouds'), sunset: cel('relay-clouds'),
  workbench: mediaUrl('/home-art/workbench.webp'), pincer: mediaUrl('/home-art/pincer.webp'),
  street: cel('bus-empty'), shoulder: cel('beads-empty'),
}

const shots = {
  radio: 'ambulance', desk: 'dispatch', roof: 'relay', windows: 'ice', clinic: 'clinic',
  storm: 'street', bench: 'workbench', stop: 'bus', poster: 'poster', blink: 'blink',
  link: 'link', beads: 'beads', live: 'live', handover: 'handover',
} satisfies Record<keyof typeof illustrations, string>
export const sceneArt = (shot: keyof typeof shots) => cel(shots[shot])
export const portraits = {
  Iara: cel('iara'), Celia: cel('celia'), Beto: cel('beto'), Luz: cel('luz'),
} satisfies Record<keyof typeof cast, string>

const heist = (name: string) => mediaUrl('/heist-art/' + name + '.webp')
export type SiteJob = Prep | 'headquarters' | 'homecoming'
export const sitePainting = (job: SiteJob) => heist('site-' + job)

// When a train, lift or boat moves, its original position exposes the
// second painting. Keep the two sources together across day/night changes.
const pair = (name: string) => ({ painting: heist(name), empty: heist(name + '-empty') })
export const cityArt = {
  'river-dawn': pair('river-dawn'), 'river-dusk': pair('river-dusk'),
  underway: pair('underway'), beanstalk: { ...pair('beanstalk'), clouds: heist('beanstalk-clouds') }, floodplain: pair('floodplain'),
  'safehouse-dawn': { painting: heist('safehouse-dawn') },
  'safehouse-dusk': { painting: heist('safehouse-dusk'), clouds: heist('dusk-clouds') },
}

export function scenePaths() {
  const jobs: SiteJob[] = [...prepJobs, ...landmarks, 'headquarters', 'homecoming']
  return [
    ...Object.values(homeArt).flatMap(({ painting, tile }) => tile ? [painting, tile] : [painting]),
    ...Object.values(behind),
    ...Object.values(shots).map(cel), ...Object.values(portraits), cel('luz-body'),
    ...Object.values(cityArt).flatMap(scene => Object.values(scene)),
    ...jobs.map(sitePainting),
  ]
}
