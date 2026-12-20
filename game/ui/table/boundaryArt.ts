import { catalogKey, joinMessages, msg } from '../../engine/messages.ts'
import { type Artwork } from '../cards/artwork.ts'
import type { Brief } from '../../protocol.ts'
import { jobNames, raid, raidCount, type Heist } from '../../heist/model.ts'
import { missionName } from '../heistContracts.tsx'
import type { Chapter } from '../../story/index.ts'
import type { Face } from '../../types.ts'
import { fullArt } from '../cards/cardArt.ts'
import { title, originalIdentityName } from '../cards/names.ts'
import { faceArt } from './presentation.ts'

// Use a shot already seen in the briefing. A chapter's closing art can
// disclose a different outcome from the one this player actually earned.
export function chapterShot(chapter: Chapter) {
  return chapter.opening.findLast(line => line.art)?.art ?? 'roof'
}

export function identityArt(face: Face, cardArt: Artwork) {
  const art = faceArt(face)
  return art && fullArt(cardArt(art))
}

export const identityLabel = (face: Face) => originalIdentityName(title(face))

export const heistStage = (h: Heist) =>
  h.job === 'hq' ? msg('Finale') : msg('Raid {0} / {1}', h.stage, raidCount(h))

export function boundaryHeading(b: Brief, chapter?: Chapter) {
  if (chapter) return msg('Chapter {0} · {1}', b.chapter!, msg(catalogKey(chapter.title)))
  if (!b.heist) return msg(b.room ? 'Multiplayer' : 'Skirmish')
  const h = b.heist
  const site = raid(h)
  return joinMessages([heistStage(h), msg(site ? missionName(site) : jobNames[h.job])])
}
