import plates from '../data/reprintEmblems.json' with { type: 'json' }

// Use the published System Gateway emblem at native resolution on
// matching System Update 2021 frames. Compact scans already match.
const emblems = new Map<string, string>()
for (const { codes, box: [x, y, w, h], webp } of Object.values(plates)) {
  const image = `<image x="${x * 300 / 750}" y="${y * 419 / 1050}" width="${w * 300 / 750}" height="${h * 419 / 1050}" preserveAspectRatio="none" href="data:image/webp;base64,${webp}"/>`
  for (const code of codes) {
    if (emblems.has(code)) throw Error('Duplicate reprint emblem: ' + code)
    emblems.set(code, image)
  }
}

export function reprintEmblem(code: string) {
  const image = emblems.get(code)
  if (!image) throw Error('Missing reprint emblem: ' + code)
  return image
}
