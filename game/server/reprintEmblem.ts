import type { Card } from '../catalog.ts'
import plates from '../data/reprintEmblems.json' with { type: 'json' }

// System Update 2021 uses these crops at their original coordinates.
const emblems = new Map<string, string>()
const tracks = new Map<string, { influence: number; image: string }>()
for (const plate of Object.values(plates)) {
  const { codes, box: [x, y, w, h], webp } = plate
  const image = `<image x="${x * 300 / 750}" y="${y * 419 / 1050}" width="${w * 300 / 750}" height="${h * 419 / 1050}" preserveAspectRatio="none" href="data:image/webp;base64,${webp}"/>`
  for (const code of codes) {
    if ('influence' in plate && typeof plate.influence === 'number') {
      if (tracks.has(code)) throw Error('Duplicate influence track: ' + code)
      tracks.set(code, { influence: plate.influence, image })
    } else {
      if (emblems.has(code)) throw Error('Duplicate emblem: ' + code)
      emblems.set(code, image)
    }
  }
}

// NISEI's six Magnum Opus printings use the same marks and socket art
// with a different crop. These boxes are in the 300 × 419 viewBox.
type Detail = [keyof typeof plates, number, number, number, number]
const champions: Record<string, [Detail, Detail?]> = {
  '28001': [['30006/pips/25', 279.2, 308.7, 10.4, 67.4], ['30002', 273.3, 375.9, 24.1, 24.4]],
  '28002': [['30011/pips/25', 279.2, 308.7, 10.4, 67.4], ['30018', 273.5, 376, 24, 24.1]],
  '28003': [['30041/pips/25', 15.2, 324.9, 10.3, 67], ['30050', 2.5, 393.7, 33, 27.7]],
  '28004': [['26051/pips/25', 276.3, 316, 10.3, 66.4], ['30054', 274.1, 384, 16, 18.3]],
  '28005': [['30049/pips/25', 276.1, 315.4, 10.3, 67.1], ['30062', 275, 383.3, 15.5, 19.7]],
  '28006': [['30071/pips/25', 15.8, 323.8, 10.1, 66.7]],
}
for (const [code, [track, badge]] of Object.entries(champions)) {
  const paint = ([key, x, y, w, h]: Detail) =>
    `<image x="${x}" y="${y}" width="${w}" height="${h}" preserveAspectRatio="none" href="data:image/webp;base64,${plates[key].webp}"/>`
  const donor = plates[track[0]]
  if (!('influence' in donor)) throw Error('Missing track: ' + code)
  tracks.set(code, { influence: donor.influence, image: paint(track) })
  if (badge) {
    // The newer printings have different colors behind the emblems.
    const clip = code === '28002'
      ? '<path d="M274 382Q275 376 283 377Q295 377 294 387L291 395 288 396 286 399H282L278 396 277 393 274 391Z"/>'
      : code === '28003' ? '<circle cx="20.3" cy="404.4" r="11"/>' : ''
    emblems.set(code, clip ? '<clipPath id="mark">' + clip + '</clipPath>' +
      '<g clip-path="url(#mark)">' + paint(badge) + '</g>' : paint(badge))
  }
}

export function reprintEmblem(c: Card, code: string) {
  const emblem = emblems.get(code), track = tracks.get(code)
  if (Boolean(emblem) !== !c.faction.startsWith('neutral_') ||
      Boolean(track) !== (code === '28006' || c.type !== 'identity' && c.type !== 'agenda') ||
      (track && track.influence !== c.influence)) {
    throw Error('Wrong reprint details: ' + code)
  }
  return (track?.image ?? '') + (emblem ?? '')
}
