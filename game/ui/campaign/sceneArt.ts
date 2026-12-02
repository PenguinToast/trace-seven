import type { illustrations } from '../../story/index.ts'
import { mediaUrl } from '../../mediaUrl.ts'

const names = {
  radio: 'ambulance',
  desk: 'dispatch',
  roof: 'relay',
  windows: 'ice',
  clinic: 'clinic',
  storm: 'street',
  bench: 'workbench',
  stop: 'bus',
  poster: 'poster',
  blink: 'blink',
  link: 'link',
  beads: 'beads',
  live: 'live',
  handover: 'handover',
}
export const sceneArt = (shot: keyof typeof illustrations) => mediaUrl('/cel-' + names[shot] + '.webp')
