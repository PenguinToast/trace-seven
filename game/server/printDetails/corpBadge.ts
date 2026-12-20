import { corpRegistration } from './corpRegistration.ts'
import type { Card } from '../../catalog.ts'

// Traced from the original Core identity emblems. Later publisher glyphs
// have different letterforms, trees and insignia. Ice uses the same marks
// in a reversed, silver finish down the right-hand rail.
const ramp = (id: string, colors: string[], diagonal = false) =>
  '<linearGradient id="' + id + '" x2="' + (diagonal ? '.65' : '0') + '" y2="1">'
    + colors.map((c, i) => '<stop offset="' + i / (colors.length - 1) + '" stop-color="#' + c + '"/>').join('')
    + '</linearGradient>'

const socket = ramp('cbSocket', ['19181c', 'b5aca2', '27242b', '100c15', '07070c'], true)
const silver = ramp('cbSilver', ['a09aa5', 'fff', 'c4c2c9', 'fefefe', '938b99'], true)
const iceInk = '#969293'
const plate = (r: number, fill: string) => '<circle r="' + r + '" fill="' + fill + '"/>'
const disk = (ice: boolean) => ice
  ? plate(16.45, '#fff') + plate(14.7, iceInk) + plate(12.9, '#fff')
  : socket + plate(17.25, 'url(#cbSocket)') + plate(14.8, '#17141a')

function haas(ice: boolean) {
  const backing = ice
    ? '<path fill="#fff" d="M-12.3-11.8H12.3Q22.2 0 12.3 11.8H-12.3Q-22.2 0-12.3-11.8Z"/>'
    : socket + silver + ramp('cbHB', ['180e25', '3d2949', '211429', '0d0914'])
      + '<path fill="url(#cbSocket)" d="M-12.6-12.5H12.6Q23.2 0 12.6 12.5H-12.6Q-23.2 0-12.6-12.5Z"/>'
  // A lightning bolt runs through the gap between the H and B.
  return backing + '<path fill="' + (ice ? iceInk : 'url(#cbSilver)') + '" stroke="' + (ice ? iceInk : '#17121b')
    + '" stroke-width="1.45" d="M-11-8.9H11Q13.6-6 14-1.8L12.7 0L14 1.8Q13.6 6 11 8.9H-11Q-13.6 6-14 1.8L-12.7 0L-14-1.8Q-13.6-6-11-8.9Z"/>'
    + (ice ? '<path fill="none" stroke="#fff" stroke-width=".48" d="M-10.85-8.4H10.85Q16.95 0 10.85 8.4H-10.85Q-16.95 0-10.85-8.4Z"/>' : '')
    + '<path fill-rule="evenodd" fill="' + (ice ? '#fff' : 'url(#cbHB)') + '" d="'
    + 'M-10.4-6.4H-7.7V-1.4H-2.9V-6.4H-1.4L-2.4-1.7L-1.2-2.3L-2 1.3L-.9.8L-2 6.4H-2.9V1.4H-7.7V6.4H-10.4Z'
    + 'M1.5-6.4H7C11.4-6.4 11.6-1.4 8.8 0C11.7 1 11.6 6.4 7 6.4H-1.3L2-1.6L.7-1.1L2-4.6L.8-4.2Z'
    + 'M2.5-4.25V-1.15H6.6C8.7-1.15 8.8-4.25 6.6-4.25ZM2.5 1.15V4.25H6.6C8.8 4.25 8.7 1.15 6.6 1.15Z"/>'
}

function jinteki(ice: boolean) {
  const rim = ice ? '' : ramp('cbGold', ['a18b49', 'f3e6ae', '765829', 'f1e8ae', '7a6433'], true)
    + plate(13.7, 'url(#cbGold)') + plate(12.8, '#542821') + plate(12.35, '#fff')
  return disk(ice) + rim
    + '<path fill="' + (ice ? iceInk : '#121115') + '" fill-rule="evenodd" transform="scale(.052) translate(-375 -451)" d="'
    + 'M324 592Q328 574 365 540Q367 526 355 518L329 491L308 489L302 477L283 466L265 471L270 452L278 438L301 444L307 457L334 474L335 459L341 464L336 481Q352 505 386 507L405 484L400 458Q374 455 362 437Q345 418 325 433Q310 441 293 419L278 424L266 410L279 404L279 386L296 390L309 406Q303 436 327 423Q347 409 379 421Q376 410 347 404Q320 397 305 381'
    + 'L279 374L266 377L242 361L215 366L198 354L207 343L201 329L205 316L219 300L248 297L253 282L277 274L288 279L302 274L333 286L355 261L414 261L434 252L454 258L472 255L493 264L536 303L510 310L482 298L477 314L500 323L514 317L545 343L533 355L549 371L521 373L511 389L526 404L499 424L500 442L476 459L455 456L439 475L501 474L516 464L511 449L535 420L551 419L563 437L573 438L571 453L554 452L540 469L514 482L462 486Q452 509 422 504Q399 518 449 515L497 505L492 493L537 489L532 498L539 507L521 500L478 521Q458 541 412 523Q387 551 368 577L368 592C530 594 536 648 362 651Q250 650 218 615Q245 595 324 592Z'
    + 'M333 375Q337 363 323 351L323 332L332 323L349 343L374 335L395 359L372 368L365 382Z'
    + 'M424 457Q409 441 396 411L411 374L424 381L444 361L474 349L453 370L456 383L428 389L431 399L418 406L415 435L435 452Z'
    + 'M318 376Q341 382 371 402Q333 399 318 376ZM361 424L390 447Q373 444 361 424ZM425 496Q422 487 451 485Q448 497 425 496Z"/>'
}

function nbn(ice: boolean) {
  const ink = ice ? iceInk : '#151336'
  const antenna = ice ? iceInk : 'url(#cbAntenna)'
  const n = 'M-14.65 2.25L-12.85-2.25H-11.25L-8.65.85L-7.4-2.25H-5.95L-7.75 2.25H-9.35L-11.95-.85L-13.2 2.25Z'
  const arcs = '<path fill="' + antenna + '" d="M0-12.35A12.35 12.35 0 0 0-11.87-3.4H-10.1A10.7 10.7 0 0 1 0-10.7Z'
    + 'M-.6-10A10 10 0 0 0-9.45-3.4H-7.8Q-5.6-7.8-.6-8.5ZM-.85-7.45Q-5-7-7-3.4H-4.95Q-3.3-5.5-.85-5.95Z'
    + 'M-11.9 3.5Q-9.9 10.4-2.05 12.1L-1.9 10.4Q-7.95 9-10.1 3.5ZM-9.4 3.5Q-7.35 8.4-1.8 9.6L-1.65 8.1Q-5.8 7.25-7.75 3.5Z'
    + 'M-6.95 3.5Q-5.15 6.7-1.6 7.25L-1.45 5.7Q-3.6 5.2-4.95 3.5Z"/>'
  return disk(ice) + (ice ? '' : ramp('cbAntenna', ['b59116', 'ffdf3b', 'd69c15', 'ffe353', 'bd911c']) + plate(13.75, '#fff'))
    + arcs + '<g transform="scale(-1 1)">' + arcs + '</g>'
    + '<g transform="scale(' + (ice ? '.92' : '1') + ')" fill="#fff">'
    + '<path fill="' + ink + '" stroke="#fff" stroke-width=".55" d="M-15.55 2.9L-13.3-2.95H-6.55L-4.2-2.35L-3.65-3.7H2.7Q4.7-3.7 5.55-2.4L7-2.95H15.55L13.25 2.9H5L4.2 2.4Q3.05 3.7.6 3.7H-6.6L-6.05 2.3L-7.6 2.9Z"/>'
    + '<path d="' + n + '"/><path transform="translate(20.6)" d="' + n + '"/>'
    + '<path fill-rule="evenodd" d="M-5.7 3L-3.3-3H2.15C5.75-3 6-1 2.65 0C5.2.4 4.3 3 1 3Z'
    + 'M-2.1-.55H1.3C3.05-.55 3.4-2 1.8-2H-1.5ZM-3.1 2H.6C2.25 2 2.8.55.95.55H-2.5Z"/></g>'
}

function weyland(ice: boolean) {
  return (ice ? '' : socket + silver
    + ramp('cbW', ['c9ece3', '487363', '2f483f', '11151e'])
    + ramp('cbPyramid', ['74777d', '383b4b', '0d101a'], true))
    + (ice ? '<path fill="#fff" stroke="#fff" stroke-linejoin="round" stroke-width="2" d="M0-23.5L8-10L10.2-14.65H16.7L13-2.4L21 10.8L0 14.1L-21 10.8L-13-2.4L-16.7-14.65H-10.2L-8-10Z"/>'
      : '<path fill="url(#cbSocket)" d="M0-23.5L8.2-9.8L9.45-13H16.7L13-2.4L21 10.8L0 15.25L-21 10.8L-13-2.4L-16.7-13H-9.45L-8.2-9.8Z"/>')
    + '<path fill="' + (ice ? iceInk : 'url(#cbPyramid)') + '" d="M0-20.8L18.7 9.5L0 13.3L-18.7 9.5Z"/>'
    + '<path fill="' + (ice ? '#fff' : 'url(#cbW)') + '" d="M-15.5-12H-11.25L-6.4 1.65L0-12.7L6.4 1.65L11.25-12H15.5L6.5 11.4L0-4.5L-6.5 11.4Z"/>'
    + '<path fill="' + (ice ? '#fff' : 'url(#cbSilver)') + '" d="M-14.25-11H-12.85L-6.5 5.2L0-10.4L6.5 5.2L12.85-11H14.25L6.5 9.15L0-6.85L-6.5 9.15Z"/>'
    + '<path fill="' + (ice ? '#fff' : '#191b34') + '" d="M0 .75L4.15 10.9H-4.15Z"/>'
    + '<path fill="' + (ice ? iceInk : '#090c14') + '" d="M0 3.3L2.65 10H-2.65Z"/>'
}

export function corpEmblem(faction: string, ice = false): string {
  switch (faction) {
    case 'haas_bioroid': return haas(ice)
    case 'jinteki': return jinteki(ice)
    case 'nbn': return nbn(ice)
    case 'weyland_consortium': return weyland(ice)
    default: return ''
  }
}

// Preserve the proportions of the crest when the source is slightly skewed.
export function corpAnchor(c: Card, code: string) {
  const { x, y, sx, sy } = corpRegistration(code)
  const u = c.type === 'ice' ? 278.5 : 22.5
  return { x: x + u * sx, y: y + 394.5 * sy, scale: (sx + sy) / 2 }
}

export function corpBadge(c: Card, code: string): string {
  if (code >= '26000' || code === '23101' || c.side !== 'corp' || c.type === 'identity') return ''
  const ice = c.type === 'ice'
  const mark = corpEmblem(c.faction, ice)
  if (!mark) return ''
  const { x, y, scale } = corpAnchor(c, code)
  const haas = c.faction === 'haas_bioroid'
  const weyland = c.faction === 'weyland_consortium'
  const placement = ice
    ? haas ? 'translate(.45 -1.4) rotate(-90)' : weyland ? 'translate(-.1 -.8) rotate(-90) scale(.895)' : 'translate(-1.25 0) rotate(-90)'
    : haas ? 'translate(2 2.5)' : weyland ? 'translate(.55 3.5)' : 'translate(-.9 .9)'
  return '<g transform="translate(' + x + ' ' + y + ') scale(' + scale + ') ' + placement + '">' + mark + '</g>'
}
