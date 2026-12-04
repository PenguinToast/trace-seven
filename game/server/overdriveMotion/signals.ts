import { art, crop, glow, move, pulse } from './motion.ts'

// The original paintings share a 1536 × 1024 canvas. Keep all the cutouts
// in those coordinates, including the horizontal crop of the full-bleed print.
const painting = `<g transform="translate(138.49 0) scale(${1024 / 488})">${art}</g>`

function haven() {
  // Rain runs down the glass behind the projection, stopping at the sill.
  const drops = Array.from({ length: 23 }, (_, i) => {
    const x = 524 + (i * 163) % 971
    return move('translate', 2.9 + i % 5 * .49, '0 -120;0 680',
      `<path d="M${x} 0l-2 74" stroke="#bfebfa" opacity=".36" stroke-width="2"/>${glow(x - 2, 74, 4, 9, 'cyan', .8)}`, -i * 1.13)
  }).join('')
  const window = crop('rain', `M516 87L1536 0V417L1381 454L1385 652H1212L1251 555L1288 391
    L1150 284L1022 305L894 377L1002 458L1030 559L928 635L677 652L682 512L736 435L693 253L538 133Z`, drops)
  const wave = crop('scales', 'M915 377Q948 349 1010 340Q1074 332 1150 376L1154 401Q1108 375 1048 392Q964 411 915 385Z',
    move('translate', 3.8, '1180 0;887 0;887 0', `<path d="M0 334l-38 72" stroke="#e8fff7" opacity=".68" stroke-width="6"/>
      ${glow(-17, 370, 54, 61, 'jade', .8)}`))
  const beam = Array.from({ length: 8 }, (_, i) => pulse(2.6, '0;.9;.9;0',
    move('translate', 2.6, `1108 556;${1092 + 8 * i} 466;${1058 + 13 * i} 398`, glow(0, 0, 5, 8, 'jade'), -i * .33), -i * .33)).join('')
  return window + wave + beam
    + pulse(3.8, '.18;.5;.8;.22;.18', glow(1110, 551, 112, 63, 'jade') + glow(942, 375, 9, 9) + glow(414, 400, 22, 18, 'jade'))
}

function capacitor() {
  const core = crop('induction', 'M641 495A114 114 0 1 0 869 495A114 114 0 1 0 641 495Z',
    move('rotate', 7.4, '0 755 495;360 755 495', painting))
  const sparks = Array.from({ length: 8 }, (_, i) => {
    const x = 735 + i * 43, y = 86 + (i * 37) % 120
    return `<path d="M818 268Q${x} ${y - 43} ${x + 24} ${y}" stroke="#ffdf90" pathLength="120" stroke-width="4"
      stroke-dasharray="18 478" fill="none"><animate attributeName="stroke-dashoffset" dur="2.2s" values="20;-476"
      begin="-${[0, .09, .14, 1.5, .07, .21, 1.47, .02][i]}s" repeatCount="indefinite"/></path>`
  }).join('')
  return core + sparks + pulse(2.2, '1;.24;.24;.11;.2;.15;.56;.12;1', glow(819, 266, 118, 113, 'blue') + glow(821, 268, 57, 42))
    + pulse(4.4, '.07;.88;.32;.07', glow(755, 495, 142, 146, 'cyan'))
}

function crosslink() {
  // Rotate the blades in their local plane. The hubs, guards and cables
  // stay fixed, even where the blades disappear behind the motor housings.
  const rotor = (id: string, x: number, y: number, tilt: number) =>
    `<g transform="translate(${x} ${y}) rotate(${tilt}) scale(1 .18)">
      ${crop(id, 'M-112 0A112 112 0 1 1 112 0A112 112 0 1 1 -112 0M-28 0A28 55 0 1 0 28 0A28 55 0 1 0 -28 0',
        move('rotate', 1.12, '0;360', '<path d="M-111 12Q-88 -42 14 -12L110 -15Q83 39 -10 11Z" fill="#1d132d" opacity=".36"/>'))}
    </g>`
  const wires = ['M200 96Q522 402 674 427', 'M1128 451Q1332 428 1473 306'].map((d, i) =>
    `<path d="${d}" stroke="#baffe5" stroke-width="5" fill="none" stroke-linecap="round" pathLength="100" stroke-dasharray="9 250">
      <animate attributeName="stroke-dashoffset" values="11;-248" dur="4.8s" begin="${i ? -2.6 : 0}s" repeatCount="indefinite"/></path>`).join('')
  return rotor('leftRotor', 649, 236, -2) + rotor('rightRotor', 1155, 222, -2) + wires
    + pulse(4.8, '.14;.2;.3;.85;.22;.32;.18;.16;.14', glow(869, 390, 138, 124, 'jade') + glow(869, 390, 41, 41))
    + pulse(2.4, '.07;.9;.12;.07', glow(971, 164, 18, 31, 'jade') + glow(332, 443, 14, 16, 'jade'))
}

function afterimage() {
  const ghost = [234, 269, 389, 415, 502, 531, 601].map((y, i) => {
    const delay = -i * .38
    return pulse(5.3, '0;0;.93;.58;0;0;0',
      move('translate', 5.3, '0 0;0 0;25 0;-12 0;0 0;0 0;0 0',
        crop('echo' + i, `M984 ${y}h360v${i % 2 ? 10 : 21}H984Z`, painting), delay), delay)
  }).join('')
  const reflection = crop('lenses', `M653 266Q793 222 908 280L912 334L881 368L761 321L646 287Z
    M1010 329Q1224 274 1286 329L1272 410L1109 351Z`, move('translate', 4.9, '540 0;1330 0;1330 0',
    '<path d="M0 200l-130 300m155 -300L-105 500" stroke="#bfe9f8" stroke-width="11" opacity=".36"/>'))
  return ghost + reflection + move('translate', 4.9, '0 335;1536 343;1536 343',
    glow(0, 0, 210, 25, 'red') + glow(0, 0, 84, 5))
    + pulse(4.9, '.16;.26;.93;.15;.19;.16', glow(921, 340, 91, 38, 'red') + glow(1267, 337, 98, 127, 'cyan', .47))
}

export function signals(system: 'haven' | 'capacitor' | 'crosslink' | 'afterimage') {
  return `<g transform="translate(-66 0) scale(${488 / 1024})">${{ haven, capacitor, crosslink, afterimage }[system]()}</g>`
}
