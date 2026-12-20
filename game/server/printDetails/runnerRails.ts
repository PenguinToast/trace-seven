import type { Card } from '../../catalog.ts'
import { runnerRegistration } from './runnerRegistration.ts'
import { runnerCost } from './costInk.ts'

// Edges traced on the supplied 750 × 1050 FFG scans. Draw only the
// highlights and shadows of the bevels. The scan supplies the surface
// colors, illustration and reflections underneath the restored lines.
const line = (ink: string, opacity: number, width: number, d: string) =>
  `<path stroke="${ink}" stroke-opacity="${opacity}" stroke-width="${width}" d="${d}"/>`
const dark = (d: string) => line('#100d10', .59, 1.9, d)
const light = (d: string) => line('#fff', .58, 1.6, d)

// All four non-identity frames use the same two-part brass rim. The
// facets cross the ring at diametrically opposite points.
const arcs = (r: number) => {
  const d = +(r * .212).toFixed(2), e = +(r * .977).toFixed(2)
  return `M${84 - d} ${92 - e}A${r} ${r} 0 0 1 ${84 + e} ${92 + d}M${84 - e} ${92 - d}A${r} ${r} 0 0 0 ${84 + d} ${92 + e}`
}
const credit = 'M119 70C111 58 99 51.5 84 51.5A40.5 40.5 0 1 0 123.3 82L113 72V65M111 59L119 51L129 61V74L122 81'
const dial =
  '<defs><linearGradient id="brass" gradientUnits="userSpaceOnUse" x1="57" y1="15" x2="104" y2="168">' +
    '<stop stop-color="#fff4c9"/><stop offset=".35" stop-color="#ffdc85"/>' +
    '<stop offset=".62" stop-color="#b8863f"/><stop offset="1" stop-color="#573c25"/>' +
  '</linearGradient><linearGradient id="facet" x2="80%" y2="100%">' +
    '<stop stop-color="#694726"/><stop offset=".46" stop-color="#fff5c4"/>' +
    '<stop offset=".62" stop-color="#bc8642"/><stop offset="1" stop-color="#654125"/>' +
  '</linearGradient></defs>' +
  line('#201511', .9, 15, arcs(69)) +
  line('url(#brass)', .98, 11, arcs(69.5)) +
  line('#3a2519', .9, 2.7, arcs(70)) +
  line('#fff1c8', .74, 1.7, arcs(67.4)) +
  line('#fff6cf', .5, 1, arcs(73.9)) +
  line('#1c1716', .91, 2.4, 'M10 75A76 76 0 0 1 68 18M158 108A76 76 0 0 1 100 166') +
  '<path fill="url(#facet)" d="M99 168L100 154L145 108L159 108Q142 115 134 132Q124 148 108 156Z"/>' +
  '<path fill="#524029" d="M9 76A76 76 0 0 1 68 17L65 28L21 74Z"/>' +
  line('#c79854', .68, 1.7, 'M11 75A74 74 0 0 1 66 20M156 109A74 74 0 0 1 100 164') +
  '<path fill="#fff6df" d="M7 77L20 76L66 30L68 16Q61 30 43 41Q30 49 17 70Z"/>' +
  line('#ddb06a', .92, 2.3, 'M10 76H19L65 30L68 19') +
  light('M11 74H19L64 28L68 18M100 165L101 155L147 109H155') +
  line('#1d1c21', .9, 7.4, credit) + line('#fffdfa', 1, 4.5, credit)

const hardware =
  dark('M123 13H679L726 63V197M132 29H673L710 68V197M726 375V511M17 371V536L49 569H115M33 371V530L60 555H108') +
  light('M129 17H677L721 64V194M141 24H674L716 68V197M722 375V505M22 371V533L52 564H110') +
  // Nameplate and stepped surround above the type line.
  dark('M716 517H122L106 545L122 574H715M712 603H68V641L62 650L37 625H0M72 971H647') +
  light('M708 521H124L110 545L124 570H709M710 600H66M74 974H642')

const resource =
  dark('M185 11H734M159 69H750M655 73V547M675 588V1050M639 517V1050M0 492Q306 453 631 514') +
  light('M184 16H738M160 63H749M647 550V1050M0 487Q306 449 624 508')

// The cord crosses the raised illustration rim. Stop at each crossing.
const eventArc =
  line('#221724', .62, 2.3, 'M671 199C706 255 723 310 713 366') +
  line('#fff', .79, 2.6, 'M682 199C714 255 726 310 721 366M648 513A342 284 0 0 1 512 599')
const eventBase =
  light('M0 667Q60 624 124 624H260') +
  dark('M0 657Q59 617 123 617H225M0 677Q58 630 125 630H226') + eventArc
const event = eventBase +
  dark('M50 3H716Q737 4 737 44T717 84H162') +
  light('M66 9H711Q726 9 726 44T710 73H159')
// Reflective frames put the highlight outside the nameplate.
const metalEvent = eventBase +
  light('M50 2H716Q735 4 735 44T717 81H162') +
  dark('M66 6H711Q728 8 728 44T710 76H159')

const program =
  // Memory housing and the upper rim of the strength dial.
  dark('M163 13H262V95H185L160 70M175 24H251V84H189L175 70Z M0 955C17 946 37 937 65 937C119 937 151 963 161 1010') +
  light('M173 17H258V90H187L165 68M2 951Q30 934 66 934C105 934 134 950 151 976')

const identity =
  // The faction emblem at the right and the circuit behind the portrait
  // vary by faction. Trace the shared title strips and lower panel only.
  dark('M184 17L237 71H603M310 81L340 113H673M23 130H126L166 90V18M28 120V49L54 23H157V87L122 121H28') +
  light('M189 17L238 66H603M316 81L342 107H670M24 126H125L162 88V19') +
  dark('M78 974V786L69 777V756H135V765H160L184 742H245V735H268L276 742H294V734H450V742H468L477 735H497V742H562L585 765H612V756H674V777L667 785V880') +
  light('M73 969V784M75 751H136M138 759H157L182 737H242M299 730H447M502 737H564L587 759H610M616 751H673') +
  dark('M626 908H714L729 924V1036H651L626 1011Z M634 915H710L720 925V1027H654L634 1007Z') +
  light('M629 912H712L724 924V1032H653L629 1009Z')

const trim: Record<string, string> = { identity, hardware, resource, event, program }

export function runnerRails(c: Card, code: string) {
  const cost = c.type === 'identity' ? '' :
    '<g opacity=".86">' + dial + runnerCost(c, code) + '</g>'
  // Only the smaller brass dial appears on the full-bleed event.
  if (code === '23100')
    return '<g fill="none" stroke-linejoin="round" transform="scale(.4 .399048) translate(75.4 74) scale(.7745) translate(-84 -92)">' + cost + '</g>'
  const { sx, sy, x, y } = runnerRegistration(c, code)
  const metal = c.type === 'event' && ['neutral_runner', 'apex', 'adam'].includes(c.faction)
  const inner = metal ? metalEvent : trim[c.type]
  if (!inner) throw Error('Unknown Runner bezel: ' + code)
  // Apex uses translucent light panels. Preserve their softer outlines.
  return `<g fill="none" stroke-linejoin="round" transform="translate(${x} ${y}) scale(${sx * .4} ${sy * 419 / 1050})">` +
    (c.faction === 'apex' ? '<g opacity=".45">' + inner + '</g>' : inner) +
    cost + '</g>'
}
