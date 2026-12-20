import type { Card } from '../catalog.ts'

// Original vector illustrations. An illuminated pictogram above a city
// varies by subject. The skyline, atmospheric perspective and projection
// follow the printing code, independently of language and resolution.
const signs: [RegExp, string][] = [
  [/molotov|blaze|sizzler|furnace|phlegethon|spite|dvesha/,
    'M-5 42Q-42 31-24-9Q-25 5-14 12Q-17-19 6-46Q0-20 18-6L23-22Q43 22 8 42Q21 25 2 8Q2 24-7 25Z'],
  [/caterpillar/,
    'M-39 12L-28 4L-14 2L-5-10L9-11L18-24H34L40-16V-6L32 2H22L14 14H0L-9 25H-32Z M-28 4L-23 25M-14 2L-9 25M-5-10L0 14M9-11L22 2M20-24L13-36M29-24L35-36M30-13H32M10 14V22M-13 25V33M-27 25V33'],
  [/monarch|termite|epiph4ny|genesis|hope/,
    'M0 12Q-15-23-42-27L-38 3L-14 9L-31 16L-19 32Z M0 12Q15-23 42-27L38 3L14 9L31 16L19 32Z M0 27V-12L-9-25M0-12L9-25'],
  [/talent|hype|sisters|glee|red_carpet|almenara|for_the_laughs|popular_demand/,
    'M0-44L11-12L44-4L12 8L0 39L-11 8L-44-4L-12-12Z M-26-22L-36-32M26-22L36-32M-26 19L-36 29M26 19L36 29'],
  [/market|trading|monopoly|transactions|portfolio|rate_hike|double_down|luxe|consolidation|dark_pool/,
    'M-37 34V15H-28V34ZM-17 34V6H-8V34ZM3 34V12H12V34ZM23 34V-6H32V34Z M-38 0L-14-23L4-10L37-37H15M37-37V-16'],
  [/smash|horde|riot|carri|cloudburst|pulse|stim|gish|reroute|crunch|foxtrot/,
    'M31-43H1L-31 7H-8L-20 43L34-11H9ZM-39-17H-23M22 21H38'],
  [/bowstring|kyuudoka|gandiva|sniper|trail|cartograph|stakeout|calling|moment_of_truth/,
    'M-35 35L32-32M11-32L40-40L32-11L25-25Z M-32 11L-32 32H-11M-43-9H-27M9 27V43M-3-31A28 28 0 0 0-27 12M-12 27A28 28 0 0 0 31 3'],
  [/anger|angler|mastiff|anklebiter|thicket|trojan|mako|walrus|lab_rat|gemon|maron|lamis/,
    'M-38-36L-12-21H12L38-36L30 9L10 35H-10L-30 9Z M-25-5L-11 3L-14 8ZM25-5L11 3L14 8ZM-7 20H7L0 28Z'],
  [/p4in|seed|thistle|recycling|waste|p3tri|repu|mis[e]_|neutralizing|snickerdoodle/,
    'M0 41V-6M0 20Q-39 24-37-13Q-7-16 0 20ZM0 3Q-2-33 34-38Q40 1 0 3ZM-20 41H20'],
  [/chron|retro|nostalg|future|echo|monday|negative|tenuki|acheron|cocytus/,
    'M-29-36H29V-20L8 0L29 20V36H-29V20L-8 0L-29-20Z M-15-21H15L0-6ZM-17 29L0 19L17 29Z M0 6V11'],
  [/flood|broadcast|engagement|communalink|billboard|zdnet|doublespeak|smear|snikr/,
    'M-25 36H25L0-8ZM0-8V39M-12 20H12M-19-30Q-39-14-20 1M19-30Q39-14 20 1M-29-38Q-51-14-31 8M29-38Q51-14 31 8M0-22L6-16L0-10L-6-16Z'],
  [/vulcan|waldemar|blockade|bouncer|adaptive|kwolek|injunction|patent|clearance|deniability|diligence|rasmin/,
    'M0-40L35-27L29 13L0 41L-29 13L-35-27Z M0-20L13-8L6 0L10 15H-10L-6 0L-13-8Z'],
  [/sonia|storage|process|reverse|fuzzing|salvage|curator|drive|remodulat|fragment|multitask/,
    'M-29-29H29V29H-29ZM-18-18H18V18H-18Z M-10 0L0-10L10 0L0 10Z M-12-40V-29M12-40V-29M-12 40V29M12 40V29M-40-12H-29M-40 12H-29M40-12H29M40 12H29'],
  [/nootropic|hormone|mind|cerevue|syna|project|kaede|klesha|vipaka|moha|tulpa|compulsion/,
    'M-19-42C-19-17 19-19 19 0S-19 17-19 42M19-42C19-17-19-19-19 0S19 17 19 42M-16-35H16M-10-26H10M-14-5H14M-14 5H14M-10 26H10M-16 35H16'],
  [/stolen|dots|mixer|contacts|network|kampala|hamdan|horoscope/,
    'M-30-4L-12-35L32-18L20 31L-16 35Z M-30-4L20 31L-12-35L-16 35L32-18Z'],
  [/./, 'M-43 0Q0-47 43 0Q0 47-43 0Z M0-18A18 18 0 1 0 .1-18ZM0-7L7 0L0 7L-7 0Z M0-29V-40M0 29V40'],
]

export function rebootScene(card: Card, accent: string) {
  let state = Number(card.code)
  const roll = (bound: number) => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    return Math.floor(state * bound / 4294967296)
  }
  const x = 91 + roll(104), y = 65 + roll(14)
  const sky = ['#482465', '#285784', '#436e73', '#722e4d', '#8b443d'][roll(5)]
  const paths: string[] = [
    '<defs><radialGradient id="dawn" gradientUnits="userSpaceOnUse" cx="' + x + '" cy="' + (y + 30) + '" r="180">' +
    '<stop stop-color="' + accent + '"/><stop offset=".55" stop-color="' + sky + '"/><stop offset="1" stop-color="#091425"/></radialGradient></defs>',
    '<path fill="url(#dawn)" d="M0 0H284V168H0Z"/>',
  ]
  let stars = '', beams = ''
  for (let i = 0; i < 95; i++) stars += 'M' + roll(285) + ' ' + roll(130) + 'h1'
  for (let i = 0; i < 9; i++) beams += 'M' + (x - 14 + roll(29)) + ' 144L' + (x - 136 + roll(273)) + ' 0'
  paths.push('<path stroke="#fff" stroke-opacity=".65" d="' + stars + '"/>' +
    '<path stroke="#fff" stroke-opacity=".07" stroke-width="7" d="' + beams + '"/>')
  const sign = signs.find(([pattern]) => pattern.test(card.id))![1]
  paths.push('<g transform="translate(' + x + ' ' + y + ')" fill="none" stroke="#fff">' +
    '<circle r="64" opacity=".5"/><circle r="56" stroke-dasharray="1 7" stroke-width="4"/>' +
    '<circle r="52" opacity=".83" fill="#111829" stroke="' + accent + '" stroke-width="2"/>' +
    '<g stroke-linejoin="round" stroke-linecap="round"><path stroke="' + accent + '" stroke-width="7" opacity=".55" d="' + sign +
    '"/><path stroke-width="2.4" d="' + sign + '"/></g></g>')
  for (let z = 0; z < 3; z++) {
    let blocks = '', lights = '', edges = ''
    for (let l = -10; l < 284;) {
      const w = 6 + z * 6 + roll(11)
      const h = 116 + 11 * z + roll(22) - Math.min(110, Math.floor(Math.abs(l + w / 2 - x) * (.28 + roll(65) / 100)))
      blocks += 'M' + l + ' 169V' + h + 'h3v-4h' + (w - 6) + 'v4h3V169Z'
      if (roll(3) === 0) blocks += 'M' + (l + 4) + ' ' + h + 'v-' + roll(23) + 'h1V' + h + 'Z'
      edges += 'M' + (l < x ? l + w : l) + ' ' + (h + 2) + 'v' + roll(46)
      if (z) for (let j = h + 4; j < 165; j += 5) {
        if (roll(4) === 0) lights += 'M' + (l + 3 + roll(3)) + ' ' + j + 'h' + (2 + roll(w - 8))
      }
      l += w + roll(5)
    }
    paths.push('<path fill="#0a1327" opacity="' + [.43, .7, .98][z] + '" d="' + blocks + '"/>' +
      '<path stroke="' + accent + '" stroke-width=".8" opacity=".72" d="' + edges + lights + '"/>')
  }
  return paths.join('')
}
