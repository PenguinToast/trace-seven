import { art, crop, glow, move, pulse } from './motion.ts'

// Trace in the paintings' 960 × 640 space. Cancel the card's slice on
// reused fragments so a clipped edge lands back on the same pixels.
const paint = '<g transform="scale(1.31147541) translate(66 0)">' + art + '</g>'

// Feather only the backing patches. A stack of widening, translucent
// strokes gives the edge of a brush without blurring the animated art.
function patch(id: string, d: string, body: string) {
  return `<defs><path id="${id}Edge" d="${d}"/><mask id="${id}">
    <g stroke="white" stroke-linejoin="round" fill="white">
      <use href="#${id}Edge" stroke-width="9" opacity=".13"/>
      <use href="#${id}Edge" stroke-width="5" opacity=".26"/>
      <use href="#${id}Edge" stroke-width="2" opacity=".5"/>
      <use href="#${id}Edge" stroke="none"/>
    </g></mask></defs><g mask="url(#${id})">${body}</g>`
}

function salvage() {
  // The elevated rail curves away behind the hood and the market awning.
  const tram = crop('viaduct', 'M637 86H874V111Q758 121 642 158L638 144Z',
    move('translate', 8.6, '1020 105;940 107;860 114;780 126;700 143;620 166;540 194',
      move('rotate', 8.6, '0;-3;-6;-10;-14;-17;-19',
        '<path d="M-51 -2Q-49 -11 -39 -12H41Q51 -12 51 -6V2H-51Z" fill="#6e4145"/>' +
        '<path d="M-47 -6H47" stroke="#ffc66e" stroke-width="4" stroke-dasharray="12 3 9 3 7 5"/>' +
        '<path d="M-40 -6H46" stroke="#ffefa3" stroke-width="2" stroke-dasharray="3 1 1 6 2 3" opacity=".64"/>' +
        '<path d="M-42 -10H44M-45 -2H51" stroke="#e4a480"/>' + glow(-48, -4, 18, 8, 'amber', .85) +
        '<path d="M-50 -4h5" stroke="#fff8ce" stroke-width="2"/>', -1.3), -1.3))
  // Keep the fingertips fixed. The moving metal pivots inside the pinch,
  // above a small patch of the shadow between her chin and the chassis.
  const probe = 'M443 281L493 304L521 321L532 317Q544 340 547 359L503 373L492 334L447 317L453 298Z'
  const shadow = `<defs><linearGradient id="bench" gradientUnits="userSpaceOnUse" x1="501" x2="511" y1="289" y2="378">
    <stop stop-color="#72300c"/><stop offset=".15" stop-color="#251408"/>
    <stop offset=".34" stop-color="#211e13"/><stop offset=".62" stop-color="#32261a"/>
    <stop offset=".84" stop-color="#4c2c18"/><stop offset="1" stop-color="#502815"/>
    </linearGradient></defs>` +
    patch('neck', probe, '<rect x="435" y="274" width="124" height="107" fill="url(#bench)"/>') +
    patch('chin', 'M441 280L491 302L488 304Q472 300 444 286Z', '<g transform="translate(0 6)">' + paint + '</g>')
  const lift = move('rotate', 5.4, '1 451 300;.4 451 300;.2 451 300;.7 451 300;2.8 451 300;5.1 451 300;5.6 451 300;5.4 451 300;5 451 300;2.4 451 300;1 451 300',
    patch('forceps', probe, paint) +
    pulse(2.7, '.04;.08;.38;.69;.53;.23;.04',
      glow(519, 344, 65, 54, 'jade', .68) + glow(519, 344, 27, 24, 'cyan') + glow(519, 344, 14, 12, 'white')))
  const hands = crop('fingers', 'M434 279L441 282Q453 290 453 298Q453 310 443 313L439 317L436 325L418 320Z', paint)
  const socket = pulse(5.4, '.03;.12;.06;.1;.58;.4;.03',
    glow(578, 396, 52, 24, 'jade') + glow(578, 396, 17, 7, 'white') + glow(443, 307, 18, 11, 'cyan', .32))
  return tram + shadow + lift + hands + socket
}

function perimeter() {
  // The hem drops from its windblown position. Its lower edge always
  // covers the painted hem, so a thin strip of railing is all we expose.
  const hem = 'M319 355C339 343 353 331 386 330L405 312Q432 319 440 311L463 279L479 301Q456 349 427 368Q408 389 387 424Q372 417 360 401L367 395Q355 384 348 381Q335 386 331 395Q319 378 319 355Z'
  const street = patch('road', 'M320 355Q359 329 386 330L405 312L410 322L391 341L346 358L320 373Z',
    '<g transform="translate(0 12)">' + paint + '</g>')
  const cloth = '<g transform="translate(466 0)">' +
    move('skewY', 3.9, '-1.5;-.5;0;-.4;-1.2;-.9;-.6;-1.6;-3.1;-3.9;-3.5;-2.8;-1.5',
      '<g transform="translate(-466 0)">' + crop('coat', hem, paint) + '</g>') + '</g>'
  // The projected wedge pivots on the case. The two arcs over it run on
  // separate clocks, inside the bright channel between the metal flanges.
  const fan = crop('fan', 'M527 315L905 353V510H682Z',
    move('rotate', 4.8, '4 527 315;8 527 315;18 527 315;31 527 315;42 527 315;45 527 315;41 527 315;30 527 315;18 527 315;8 527 315;4 527 315',
      '<path fill="#ffe874" opacity=".23" d="M527 315L949 285V345Z"/>' +
      '<path stroke="#fff8ac" stroke-width="1.6" opacity=".9" d="M527 315H941M527 315L941 324"/>' +
      glow(722, 315, 208, 9, 'amber', .86)))
  const channel = 'M337 466A267 262 0 1 1 646 477L627 455A240 240 0 1 0 359 454Z'
  const arcs = crop('channel', channel,
    move('rotate', 7, '0 491 272;360 491 272',
      glow(491, 21, 132, 39, 'white', .92) + glow(491, 522, 95, 29, 'white', .8) +
      '<path d="M428 28Q484 13 546 26M472 524Q517 525 565 511" fill="none" stroke="#fffce2" stroke-width="4"/>') +
    move('rotate', 9.4, '0 491 272;-360 491 272',
      '<circle cx="491" cy="272" r="252" fill="none" stroke="#fffcca" stroke-width="6" stroke-dasharray="11 8 2 8 2 365" opacity=".84"/>'))
  return street + cloth + fan + arcs +
    pulse(3.4, '.2;.7;.22;.56;.2', glow(527, 318, 23, 18, 'white') + glow(497, 168, 8, 7, 'amber')) +
    pulse(4.8, '.07;.29;.6;.32;.07', glow(659, 261, 48, 41, 'amber') + glow(673, 312, 37, 5, 'amber'))
}

function rain(n: number, speed: number, alpha: number) {
  const streaks = Array.from({ length: n }, (_, i) =>
    `M${Math.round(91 + i * 1061 / n)} -${(i * 199) % 371}l-359 901`).join('')
  return `<path d="${streaks}" fill="none" stroke="#ecefff" opacity="${alpha}" stroke-linecap="round"
    stroke-width="${n > 30 ? 1 : 1.75}" stroke-dasharray="26 179 13 90 6 252 33 162">
    <animate attributeName="stroke-dashoffset" values="0;-761" dur="${speed}s" repeatCount="indefinite"/></path>`
}

function express() {
  // The city recedes behind the cab. Track supports cross only the open
  // skyline, their specular reflections travelling along the curved shell.
  const skyline = 'M80 0H528L458 46L400 91L361 117L282 168L174 237L80 308Z'
  const columns = crop('skyline', skyline, move('translate', 2.8, '572 0;24 0',
    '<g transform="skewX(-14)"><path d="M-37 0H1V362H-37Z" fill="#0c122a" opacity=".83"/>' +
    '<path d="M-4 3V335M-27 1V335" stroke="#534768" stroke-width="3"/>' +
    '<path d="M-13 0V360" stroke="#ffb7e3" stroke-width="4" stroke-dasharray="29 6 5 10" opacity=".76"/></g>'))
  const passing = '<g transform="skewX(-22)">' +
    '<path d="M-68 -40H40V436H-68Z" fill="#87beff" opacity=".065"/>' +
    '<path d="M-40 0V409M-29 0V409" stroke="#b1e8ff" stroke-width="3" opacity=".35"/>' +
    glow(-8, 200, 38, 278, 'cyan', .23) + '</g>'
  const glazing = 'M324 309Q323 232 366 175L449 135L506 101Q556 70 589 86Q620 152 624 234Q624 264 598 272L339 318Q324 319 324 309Z M147 331L184 271L334 191L275 296Z'
  const streams = '<path d="M636 149l-39 57 -6 17 -18 33M498 36l-29 76 -7 8 -13 32M388 209l-17 41 -13 19 -7 24" fill="none" stroke="#e2f5ff" stroke-width="2" stroke-linecap="round" opacity=".66" stroke-dasharray="2 4 11 159"><animate attributeName="stroke-dashoffset" dur="2.4s" values="0;-176" repeatCount="indefinite"/></path>'
  const windows = crop('glass', glazing, move('translate', 2.8, '966 0;158 0', passing, -1) + streams)
  const roof = crop('lacquer', 'M155 253L551 -10H892V299Q836 276 770 314L637 348L447 341L425 315L604 279Q639 260 628 213L600 91Q580 52 491 91L171 268Z',
    move('translate', 2.8, '993 0;91 0', passing, -1))
  const lamp = crop('lamp', 'M647 353Q769 276 890 305V340Q774 326 661 390Z',
    move('translate', 2.8, '984 0;380 0', glow(0, 339, 77, 68, 'white', .9)))
  const headwind = crop('downpour', 'M84 0H878V457H84Z', rain(69, 1.34, .29) + rain(23, .74, .5))
  return columns + roof + windows + lamp + headwind
}

export function city(system: 'salvage' | 'perimeter' | 'express') {
  const layers = { salvage, perimeter, express }
  return '<g transform="translate(-66 0) scale(.7625)">' + layers[system]() + '</g>'
}
