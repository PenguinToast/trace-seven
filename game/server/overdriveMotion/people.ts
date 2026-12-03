import { art, crop, glow, move, pulse } from './motion.ts'

// Rotate a painted part in its own plane. The final aperture stays put,
// including anything in front of the mechanism.
function spin(x: number, y: number, ratio: number, seconds: number, texture = art) {
  return `<g transform="translate(${x} ${y}) scale(1 ${ratio})">
    ${move('rotate', seconds, '0;360', `<g transform="scale(1 ${1 / ratio}) translate(${-x} ${-y})">${texture}</g>`)}
  </g>`
}

// Feather only the perimeter of a static repair. The cutout that moves
// across it retains the hard painted edge, including at thumbnail size.
function patch(id: string, d: string, body: string) {
  const edge = [22, 17, 13, 10, 7, 5, 3, 1].map((width, i) =>
    `<use href="#${id}Shape" stroke-width="${width}" opacity="${(i + 1) / 12}"/>`).join('')
  return `<defs><path id="${id}Shape" d="${d}"/><mask id="${id}">
    <g stroke="#fff" fill="#fff" stroke-linejoin="round">${edge}<use href="#${id}Shape"/></g>
    </mask></defs><g mask="url(#${id})">${body}</g>`
}

function switchboard() {
  // The plug, hand and screwed-down hub interrupt the annular rotor on
  // the left. The amber filaments reappear past each fixed metal collar.
  const clear = art + crop('socket', 'M482 254L400 160V334Z', `<g transform="rotate(180 482 254)">${art}</g>`)
  const rotor = crop('dial', 'M438 214A51 80 0 1 1 438 294L451 282A36 56 0 1 0 451 226Z',
    spin(482, 254, 1.57, 19, clear))
  const cables = [
    'M459 123C447 91 420 85 404 51Q394 35 394 -8',
    'M490 103C488 63 462 22 460 -5',
    'M524 126C520 65 530 35 588 -5',
    'M555 164Q569 114 608 74',
    'M588 245L610 238',
    'M571 303Q590 310 607 327',
    'M551 359Q571 388 604 410',
    'M405 335Q345 364 338 434',
    'M426 364Q374 408 363 462',
  ].map((d, i) => `<path d="${d}" pathLength="120" stroke-dasharray="19 365">
    <animate attributeName="stroke-dashoffset" values="50;-334" dur="3.7s" begin="-${[.6, .36, .14, 0, 3.63, 3.4, 3.18, 2.9, 2.72][i]}s" repeatCount="indefinite"/></path>`).join('')
  return rotor + `<g fill="none" stroke-linecap="round" stroke="#ffffce" stroke-width="2.6" opacity=".91">${cables}</g>`
    + pulse(3.7, '.12;.2;.9;.42;.18;.12;.12', glow(461, 253, 55, 30, 'amber') + glow(459, 252, 28, 11))
    + pulse(3.7, '.1;.7;.12;.12;.12;.1;.1', glow(248, 298, 21, 18, 'amber') + glow(71, 116, 8, 14, 'amber'))
    + pulse(5.8, '.05;.51;.22;.07;.05', glow(322, 165, 31, 35, 'cyan') + glow(259, 243, 22, 17, 'amber'))
}

function index() {
  // A coat and satchel pass behind the painted railing. At this distance
  // the far end of the skybridge disappears into the haze behind her hair.
  const foot = (phase: number) => move('rotate', 1.16, '-21 0 -13;21 0 -13;-21 0 -13',
    '<path d="M-1.6 -14H1L.6 -2L2 0H-1.5Z" fill="#26263d"/>', phase)
  const figure = foot(0) + foot(-.58) + move('translate', .58, '0 .5;0 -.45;0 .5',
    `<path d="M-1 -26Q-3 -31 1 -32Q5 -33 4 -28L3 -26L5 -23L4 -17L5 -9L-6 -8L-4 -23Z" fill="#38334e"/>
     <path d="M4 -24L5 -17L-5 -14L-7 -19Z" fill="#574667"/>
     <path d="M3 -31L4 -29L3 -26L5 -22" stroke="#cca8d4" stroke-width=".8" fill="none"/>`)
  const bridge = pulse(13.6, '0;.81;.82;.81;.8;.81;.73;.4;0',
    move('translate', 13.6, '-18 149;186 194', figure, -7.4), -7.4)
    + crop('railing', `M0 130L180 179V180.6L0 131.6ZM40 140H42V163H40ZM80 150H82V171H80Z
      M98 155H100V175H98ZM130 164H132V182H130ZM150 169H152V187H150Z`, art)
  // A blink follows the actual lash contours, under the glasses. The
  // reflections across the two lenses stay uninterrupted.
  const blink = (start: string, end: string, up: string, down: string) => {
    const path = (a: string, b: string, ink: string) => `<path d="${a}" ${ink}>
      <animate attributeName="d" values="${a};${a};${b};${b};${a};${a}" keyTimes="0;.397;.416;.426;.459;1"
        dur="5.9s" repeatCount="indefinite"/></path>`
    const lash = (control: string) => `M${start}Q${control} ${end}`
    const lid = `Q${up} ${start}`
    return path(lash(up) + lid, lash(down) + lid, 'fill="url(#eyelid)"')
      + path(lash(up), lash(down), 'fill="none" stroke="#221a23" stroke-width="1.7"')
  }
  const eyes = `<defs><linearGradient id="eyelid" x2=".12" y2="1">
    <stop stop-color="#2d2024"/><stop offset=".66" stop-color="#725442"/><stop offset="1" stop-color="#43322d"/>
    </linearGradient></defs>`
    + blink('278 160', '319 165', '299 145', '299 177') + blink('363 159', '405 140', '375 137', '391 163')
  const glass = crop('lenses', 'M261 166L324 162L319 179L280 190ZM349 157L415 142L411 172L367 183Z',
    move('translate', 5.9, '222 0;255 0;318 0;358 0;438 0;484 0;484 0', `
      <path d="M0 133H8L36 196H27ZM14 133H16L44 196H42Z" fill="#bcff9a" opacity=".29"/>
      ${glow(19, 166, 29, 32, 'jade', .28)}`))
  // Scrolling channels inside the green wafer stop at the robot
  // fingers and the lip of the violet spindle.
  const channels = Array.from({ length: 9 }, (_, i) => {
    const x = 380 + i * 12
    const y = 215 + i * 19 % 57
    return move('translate', 3.2 + i % 3, '0 109;0 -118',
      `<path d="M${x} ${y}v19m0 4v5m0 2v1m4 -26v9" stroke="#daff8f" stroke-width="2.4" opacity=".81"/>
       ${glow(x, y, 6, 17, 'jade', .62)}`, -i * .91)
  }).join('')
  const stream = crop('wafer', `M367 273Q377 255 397 242Q442 217 485 211Q483 254 505 292
    Q452 323 390 310L389 299Z`, channels + move('translate', 4.6, '333 0;553 0',
    `<path d="M-24 193Q-31 275 20 333" fill="none" stroke="#d6ff9b" stroke-width="2" opacity=".62"/>
      ${glow(0, 276, 19, 77, 'jade', .38)}`))
  return bridge + eyes + `<path d="M265 165L326 161M350 156L420 141" stroke="#b0e49c" opacity=".31"/>`
    + glass + stream + pulse(4.6, '.22;.68;.13;.22', glow(391, 241, 27, 15, 'jade') + glow(474, 295, 42, 29, 'jade'))
}

function backup() {
  // Rebuild the sliver of skyline under the car from the storey above,
  // retaining the original track slope, then send it behind the terminal.
  const city = crop('skyline', 'M254 134L367 91L373 156L255 187Z', patch('walls',
    'M276 166L343 141L361 143L365 159L275 181Z',
    `<g transform="translate(0 25)">${art}</g>${glow(303, 160, 58, 31, 'pink', .25)}`))
  const train = crop('tram', 'M276 178L278 166Q286 161 304 155L344 141Q354 140 360 143L365 156L361 159L278 180Z',
    art) + glow(357, 154, 15, 9, 'pink', .78) + glow(357, 154, 3.8, 3.7)
  const travel = `<g id="commuter"><animateTransform attributeName="transform" type="translate" dur="8.2s" begin="-2.4s"
    values="-170 58;-80 26;0 0;68 -18;122 -31;122 -31" keyTimes="0;.24;.41;.54;.63;1" repeatCount="indefinite"/>
    ${train}</g>`
  const pass = crop('viaduct', `M202 214Q210 211 211 196Q212 192 221 191Q226 184 221 178Q232 177 234 169
    L233 158Q250 158 250 150L300 89L384 85L373 155L364 199L217 223Z`, travel)
  const reflection = crop('glass', 'M442 49L599 0V181L404 198Z',
    '<use href="#commuter" opacity=".18" transform="translate(753 -9) scale(-.86 .95)"/>')
  const panel = (id: string, d: string, x: number, right: boolean) => crop(id, d,
    move('translate', 3.8, right ? '0 390;0 232;0 232' : '0 238;0 376;0 376',
      `<path d="M${x - 80} 0l160 4m-160 4l160 4" stroke="#fffefa" stroke-width="1.9" opacity=".84"/>
       ${glow(x, 4, 88, 17, right ? 'cyan' : 'pink', .78)}`, right ? -1.6 : 0))
  return city + pass + reflection
    + crop('curl', 'M252 181Q244 172 252 161Q264 153 260 142L263 144Q266 154 254 162Q246 170 252 181Z', art)
    + panel('source', 'M392 340L402 308L421 299L421 285L408 280L413 267L437 262L447 255L472 255L432 329L418 339Z', 430, false)
    + panel('copy', 'M534 264L539 255L582 255L555 349L545 350L534 381L500 376L522 319L558 306L556 293L553 286Z', 540, true)
    + pulse(3.8, '.14;.75;.23;.14;.14', glow(425, 274, 54, 46, 'pink') + glow(410, 299, 17, 11, 'pink'))
    + pulse(3.8, '.12;.12;.68;.27;.12', glow(550, 295, 43, 55, 'cyan') + glow(550, 305, 13, 10))
}

function workbench() {
  const underlay = patch('projection', `M436 138L503 114L574 128V138L566 141L515 163L436 148Z
    M416 172L439 162L471 171V183L442 191L416 185ZM524 164L548 155L575 162V174L551 185L524 177Z
    M439 204L495 182L546 198L525 211L574 226L572 239L516 267L453 246L452 233L475 222L439 208Z`,
    `<defs><linearGradient id="projector" x1=".24" y1=".88" x2=".68" y2=".1">
      <stop stop-color="#172e28"/><stop offset=".54" stop-color="#0b3427"/><stop offset="1" stop-color="#28664b"/>
      </linearGradient></defs>
      <rect x="401" y="98" width="193" height="181" fill="url(#projector)"/>
      <path d="M487 173L551 95L567 95L498 187ZM534 211L577 93L582 95L544 213Z" fill="#9affd6" opacity=".057"/>
      ${glow(503, 182, 108, 110, 'jade', .16)}`)
  // All five projections belong to one assembly. The fasteners and light
  // guides stay on their axes as the cover, fan and board settle in order.
  const layer = (id: string, d: string, y: number, body = art) =>
    `<g><animateTransform attributeName="transform" type="translate" dur="7.6s" begin="-1.4s"
      values="0 0;0 0;0 ${y};0 ${y};0 0;0 0" keyTimes="0;.2;.51;.63;.94;1" calcMode="spline"
      keySplines="0 0 1 1;.35 0 .65 1;0 0 1 1;.35 0 .65 1;0 0 1 1" repeatCount="indefinite"/>${crop(id, d, body)}</g>`
  const fan = crop('blades', 'M535 164A15 5.7 0 1 0 565 164A15 5.7 0 1 0 535 164Z', spin(550, 164, .38, 2.7))
  return underlay
    + `<path d="M418 158V205M446 146V204M467 158V194M487 153V188M509 151V204M528 145V191M550 152V220M570 145V211"
      stroke="#93efc8" stroke-width=".85" opacity=".52" stroke-dasharray="3 4">
      <animate attributeName="stroke-dashoffset" values="0;-14" dur="1.6s" repeatCount="indefinite"/></path>`
    + layer('chassis', 'M452 232L472 224L494 228L514 210L574 225L572 240L516 267L452 246Z', -5)
    + layer('board', 'M438 204L495 182L547 198L493 226L438 208Z', 12)
    + layer('cooler', 'M415 172L440 162L471 171L471 182L443 192L415 185Z', 23)
    + layer('fan', 'M524 164L548 155L575 162L575 174L551 185L524 177Z', 24, art + fan)
    + layer('cover', 'M436 137L504 113L575 128L575 138L565 142L563 138L515 155L514 162L502 165L436 148Z', 34)
    + pulse(7.6, '.09;.09;.16;.24;.75;.35;.16;.09', glow(502, 198, 107, 63, 'jade', .5) + glow(356, 326, 35, 31, 'jade'), -1.4)
}

export function people(system: 'switchboard' | 'index' | 'backup' | 'workbench'): string {
  return { switchboard, index, backup, workbench }[system]()
}
