import { art, crop, glow, move, pulse } from './motion.ts'

// Trace in the original 960 × 640 paintings. Undo the card's cover crop only
// for cutouts of the original image inside this coordinate system.
const paint = `<g transform="scale(${640 / 488}) translate(66 0)">${art}</g>`
export function energy(system: 'probe' | 'voltage' | 'slipstream'): string {
  const scene = system === 'probe' ? probe() : system === 'voltage' ? voltage() : slipstream()
  return `<g transform="translate(-66 0) scale(.7625)">${scene}</g>`
}

function filament(seconds: number, a: string, b: string, color: string, width: number) {
  return `<path d="${a}" stroke="${color}" stroke-width="${width}" fill="none">
    <animate attributeName="d" dur="${seconds}s" values="${a};${b};${a}" repeatCount="indefinite"/>
  </path>`
}

// Successively wider strokes taper a mask across the painted edge without
// filters. This keeps the still rim from peeking out as the subject moves.
function softEdge(id: string, d: string, width: number, content: string) {
  const paths = [1, .84, .68, .53, .4].map((t, i) =>
    `<path d="${d}" stroke-width="${width * t}" opacity="${[.09, .18, .36, .64, 1][i]}"/>`).join('')
  return `<mask id="${id}" maskUnits="userSpaceOnUse" x="0" y="0" width="960" height="640">
    <g stroke="white" stroke-linejoin="round" stroke-linecap="round" fill="none">${paths}</g>
    </mask><g mask="url(#${id})">${content}</g>`
}

function probe() {
  // The bell narrows as it rises, then unfurls around the roots of the
  // streamers. A smaller, stationary copy supplies the alley behind its lip.
  const rim = 'M306 233C303 188 342 137 401 110Q458 66 522 68Q608 69 654 156C695 212 688 270 639 294'
  const bell = rim + 'Q674 262 647 239C622 209 609 217 590 204Q542 168 492 166C449 164 452 190 407 172Q384 181 358 185Q313 192 307 233Z'
  const cap = crop('bell', bell, paint + pulse(4.8, '.08;.34;.62;.24;.08',
    glow(495, 162, 168, 54, 'jade') + glow(548, 112, 98, 54, 'blue') + glow(405, 115, 48, 16, 'cyan')))
  const swim = move('scale', 4.8, '1 1.02;1.021 .978;1.025 .97;1.011 1.01;.975 1.117;.966 1.13;.978 1.096;.99 1.05;1 1.02',
    `<g transform="translate(-505 -180)">${cap}</g>`)
  const signal = (d: string, seconds: number, begin: number) => pulse(seconds, '0;.8;1;.76;0',
    `<g><animateMotion dur="${seconds}s" begin="${begin}s" path="${d}" repeatCount="indefinite"/>
    ${glow(0, 0, 25, 22, 'cyan', .68)}${glow(0, 0, 7, 7)}</g>`, begin)
  return softEdge('alley', rim, 21, `<g transform="translate(505 180) scale(.84) translate(-505 -180)">${paint}</g>`) +
    `<g transform="translate(505 180)">${swim}</g>
    <g opacity=".35">
      ${filament(5.4, 'M513 180C502 246 434 275 394 290S332 316 292 376S247 399 199 411',
        'M513 180C493 241 478 262 403 311S327 308 288 343S286 385 219 435', '#a4fdfe', 1.3)}
      ${filament(6.8, 'M535 187C548 268 449 324 428 353S383 420 313 437S300 487 343 520',
        'M535 187C522 292 478 268 464 346S377 384 342 408S309 475 297 506', '#8adcff', 1.1)}
      ${filament(4.6, 'M498 184C478 246 388 314 316 293S200 304 170 343',
        'M498 184C473 240 393 298 308 273S215 290 181 323', '#6adbd9', .9)}
    </g>` +
    signal('M538 186C523 246 475 317 438 365C403 406 341 365 291 415Q251 476 310 492', 4.8, -.6) +
    signal('M503 186Q475 259 413 294C369 309 335 329 304 333Q284 342 267 385Q257 405 193 388', 6.3, -3.8) +
    pulse(4.8, '.09;.22;.66;.28;.09', glow(517, 217, 86, 61, 'cyan') + glow(432, 284, 22, 21))
}

function voltage() {
  // Stretch the painted discharges perpendicular to their terminal-to-terminal
  // axes. The new curves always meet the same points on the insulators.
  const hot = 'M392 143L418 131L449 124L469 142L496 150L519 141L534 145L544 160L554 173L575 175L589 179'
  const cold = 'M402 205L422 201L441 190L459 193L489 206L520 194L544 192L556 198L574 185L588 179'
  const bend = (x: number, y: number, angle: number, s: number, values: string, layer: string) =>
    `<g transform="translate(${x} ${y}) rotate(${angle})">${move('scale', s, values,
      `<g transform="rotate(${-angle}) translate(${-x} ${-y})">${layer}</g>`)}</g>`
  // Sample the smoke below the gap, then fade the replacement out at both
  // porcelain edges so the reflected light never leaves the metal.
  const backing = softEdge('gap', hot + cold, 57, `<rect x="336" y="76" width="306" height="180" fill="#091527"/>
    <g transform="translate(-179 -525) scale(1.36 2.9)" opacity=".36">${paint}</g>`)
  const main = bend(392, 143, 10.35, 1.62, '1 1;1 1.32;1 .79;1 1.27;1 1.4;1 .86;1 1.15;1 .92;1 1',
    softEdge('hot', hot, 42, paint))
  const secondary = bend(402, 205, -7.96, 1.18, '1 1;1 .66;1 .94;1 .81;1 1.47;1 1.38;1 1',
    softEdge('cold', cold, 34, paint))
  return `<linearGradient id="gapFade">
      <stop stop-color="white" stop-opacity="0"/><stop offset=".12" stop-color="white"/>
      <stop offset=".87" stop-color="white"/><stop offset="1" stop-color="white" stop-opacity="0"/>
    </linearGradient>
    <mask id="terminals"><rect x="392" y="64" width="198" height="186" fill="url(#gapFade)"/></mask>
    <g mask="url(#terminals)">${backing}${main}${pulse(2.7, '.94;.82;.47;.7;1;.82;.94', secondary)}</g>` +
    pulse(1.9, '.55;.98;.45;.9;.72;.51;.55', glow(488, 155, 118, 91, 'blue', .29) +
      glow(391, 143, 34, 36, 'cyan') + glow(393, 142, 10, 12) + glow(590, 179, 32, 33, 'cyan') +
      glow(586, 178, 14, 8) + glow(401, 205, 16, 19, 'blue') + glow(484, 296, 119, 20, 'blue', .64))
}

function slipstream() {
  // The gondola follows the sag in the cable, disappearing behind the
  // office tower before the next car comes over the ridge.
  const sky = softEdge('sky', 'M790 59L790 75', 34, `<g transform="translate(19 -6.4)">${paint}</g>`)
  const car = crop('car', 'M786 59L793 57L794 60L791 61L792 66L795 69L797 71V79Q790 83 784 79V70L789 66V61H786Z', paint)
  const cable = crop('cable', 'M618 15H868V24Q844 31 826 105L810 132H636V103H624V80H618Z',
    move('translate', 19, '85 -33;50 -19;15 -5.4;-20 6.6;-55 17.2;-90 27.4;-125 36.2;-160 43.8;-195 51', car, -6.5))
  const wake = (id: string, x: number, y: number, seconds: number, begin: number) =>
    `<mask id="${id}"><g transform="rotate(38 ${x} ${y})">${glow(x, y, 171, 63)}</g></mask>
    <g mask="url(#${id})">${pulse(seconds, '0;.74;.85;.58;0',
      move('translate', seconds, '20 14;-63 -46', paint, begin), begin)}</g>`
  const rain = (count: number, speed: number, seed: number) => {
    const streaks = Array.from({ length: count }, (_, i) => {
      const length = 4 + (i * seed % 10)
      return 'M' + (109 + i * 157 % 850) + ' ' + (i * i * seed % 609 - 122) + 'l-' + length + ' ' + length * 2
    }).join('')
    return pulse(speed, '0;.8;.8;0', move('translate', speed, '0 0;-97 194',
      `<path d="${streaks}" fill="none" stroke="#c7fdff" stroke-width=".9" opacity=".29"/>`, -seed), -seed)
  }
  const glass = 'M554 236Q612 172 668 221Q699 246 731 293L670 267L622 262Z'
  return sky + cable + wake('wake', 185, 365, .92, -.53) + wake('jet', 287, 431, .76, -.12) +
    pulse(4.4, '.25;.11;.83;.55;.18;.25', glow(805, 262, 48, 25, 'red') + glow(179, 252, 37, 21, 'red')) +
    crop('visor', glass, pulse(2.2, '0;.33;.12;0;.12;0',
      move('translate', 2.2, '61 11;-81 -19', `<g transform="rotate(-34 638 238)">${glow(638, 238, 15, 89, 'cyan')}</g>`))) +
    pulse(4.4, '.16;.56;.27;.84;.43;.16', glow(686, 331, 100, 28, 'cyan', .47) +
      glow(516, 170, 12, 18, 'cyan', .62) + glow(314, 140, 28, 22, 'jade', .64)) +
    rain(74, .82, 71) + rain(49, .59, 53)
}
