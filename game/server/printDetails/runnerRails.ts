import type { Card } from '../../catalog.ts'
import { runnerRegistration } from './runnerRegistration.ts'
import { programInk } from './runnerProgram.ts'
import { costPlate, creditDial, line } from './creditDial.ts'
import { runnerCost, scannedDesign } from './costInk.ts'

// Edges traced on the supplied 750 × 1050 FFG scans. Draw only the
// highlights and shadows of the bevels. The scan supplies the surface
// colors, illustration and reflections underneath the restored lines.
const dark = (d: string) => line('#100d10', .59, 1.9, d)
const light = (d: string) => line('#fff', .58, 1.6, d)

const hardware =
  // A double frame runs behind two raised brackets and the nameplate.
  dark('M119 13H679L727 63V197M133 29H672L712 69V197M727 368V510M715 373V495M18 139V197M33 152V193M17 367V536L50 569H115M34 371V530L60 555H108') +
  light('M129 17H677L722 64V196M139 25H674L716 66V193M722 368V505M22 144V198M22 370V533L53 564H110') +
  dark('M0 211H24M34 202L31 211V351H0M750 211H721V347M710 203V351L716 360M748 350H721L712 357') +
  light('M0 203H32M27 216V345H0M716 349V204H750M723 346H750') +
  dark('M719 517H123L106 546L122 574H712M712 603H68V641L62 650L37 625H0M72 971H655') +
  light('M725 521H125L111 546L124 569H710M715 599H64V642L38 620H0M74 974H650') +
  // Ribbed column and pins beneath the title, connector and screw.
  '<g stroke-dasharray="3.4 5.1">' + line('#151520', .28, 19, 'M726 555V743') + '</g>' +
  '<g stroke-dasharray="2 6.5">' + line('#fff', .34, 17, 'M724 552V741') + '</g>' +
  '<path stroke="#fff" stroke-width="1.9" stroke-opacity=".64" d="' +
  Array.from({ length: 12 }, (_, i) => `M${(3790 + i * 283) / 10} 589l5-6h14`).join('') + '"/>' +
  dark('M0 657H13L32 674H53Q67 674 67 690V793Q67 811 51 811H0M0 697L34 688Q50 685 50 701V784Q50 800 35 799L0 792M36 700V751M14 750V708L23 704V751ZM0 922H47L68 945V971M4 962L20 934H46L57 955L41 983H17Z') +
  light('M1 660H13L31 677H49Q63 677 63 690V786L52 792M51 806H0M10 704V753H22M0 926H46L65 947V972M8 961L22 938H44L54 955M12 963L21 948H39') +
  '<circle cx="20" cy="772" r="12" stroke="#181419" stroke-opacity=".67" stroke-width="2"/>' +
  light('M11 771Q10 781 21 782M17 767L23 773M2 992H653')

const resource =
  dark('M140 37Q152 12 190 11H734M159 69H750M655 73V552M641 74V512M639 517V1050M674 582V969M674 1031V1050M0 492Q310 452 631 514') +
  light('M147 33Q161 16 188 16H738M160 63H749M650 74V528M646 545V1050M0 487Q309 449 623 509') +
  // The stepped lip of the rules panel catches the light along its length.
  dark('M0 366H18Q30 366 30 384L70 383Q89 382 89 408L154 406Q168 405 169 416Q374 424 535 470L544 477L610 491Q623 494 628 510') +
  light('M0 395L74 391V413M0 426L151 415V466M162 462V424Q353 430 534 477M166 447Q401 453 612 500') +
  line('#28242f', .32, 2.4, 'M0 400L78 393V409M0 430L156 418V462Q395 462 615 504M170 438Q328 439 494 472M658 160L750 171M659 307H740M687 315V378H750') +
  dark('M642 532Q650 532 650 552Q664 552 664 572Q674 573 674 590M677 641H750M680 650H750M681 679H750M0 956H423V966L349 989M0 990H614') +
  light('M648 568H659V1049M679 636H750M679 653H750M684 577L714 438Q717 422 731 422H750M0 959H419M354 986H614M719 1003L743 1021')

// On the right of events the cable crosses the elliptical metal rail.
const eventBase =
  line('#fff', .77, 3.2, 'M0 667Q60 624 124 624H285M671 186C714 242 726 302 721 364M652 509Q593 575 502 604') +
  dark('M0 658Q59 617 123 617H238M0 677Q58 631 125 631H270M662 184C704 240 723 307 715 372M655 520Q606 575 521 607') +
  light('M0 682Q64 636 127 636H750M680 184Q729 253 732 334M700 404Q640 489 665 526M682 542L703 566M673 536L695 562') +
  dark('M750 141H689Q682 141 682 148V154Q682 161 689 161H750M716 411L680 491M680 533L688 526L709 548Q715 556 707 564M682 596A42 42 0 0 0 743 555') +
  light('M687 149H750M701 516A42 42 0 0 1 742 564M661 546A42 42 0 0 0 682 595M0 990H643M732 990H761') +
  line('#18161e', .46, 2, 'M312 638H750M0 994H644M733 994H761')
function eventCrown(c: Card) {
  if (c.faction === 'anarch')
    return light('M553 89Q592 110 606 122M622 134L633 145M649 162L663 176')
  const lamps = ring(649, 113, 11) + ring(689, 113, 11)
  return line('#fff', .77, 3.2, 'M553 89Q626 126 671 186') +
    dark('M540 88Q614 124 662 184') + light('M565 88Q634 123 680 184') +
    line('#181727', .46, 2, lamps) +
    light(ring(649, 113, 9) + ring(689, 113, 9) +
      'M637 110Q635 125 649 126M677 110Q675 125 689 126M692 138H757M692 163H757')
}

const event = eventBase +
  dark('M50 3H716Q737 4 737 44T717 84H162') +
  light('M66 9H711Q726 9 726 44T710 73H159')
// Reflective frames put the highlight outside the nameplate.
const metalEvent = eventBase +
  light('M50 2H716Q735 4 735 44T717 81H162') +
  dark('M66 6H711Q728 8 728 44T710 76H159')

function ring(x: number, y: number, r: number) {
  return `M${x} ${y - r}a${r} ${r} 0 1 0 0 ${2 * r}a${r} ${r} 0 1 0 0 ${-2 * r}Z`
}

const teeth = 'M0 457H6L14 469L20 460H55L65 478H94L99 470H127L131 474H151L154 479H185L190 471H206L211 468H235L242 479H322L327 474H344L349 477L353 471H375L380 479H402L406 476H425L428 479H603' +
  'M14 561L21 549H45L51 540H87L95 528L102 535H130L135 531H153L158 527L162 533H193L197 530H210L214 527H267L272 536H299L303 532H308L315 527H350L357 531H372L377 527H430L436 532H459L465 529H485L491 527H580'

const program =
  line('#292534', .33, 2.1, teeth) +
  '<g transform="translate(0 -2)">' + line('#fff', .42, 1.6, teeth) + '</g>' +
  // Hexagonal inlay either side of the panel. Stop at the pale cells
  // and leave the underlying colors and irregular grain visible.
  line('#fff', .42, 2.8, 'M0 589L16 580L39 592V618L16 632L0 623M39 592L49 586M39 618L49 624M16 632V658L0 668M16 658L40 672V702L16 718L0 708M40 672L49 667M40 702L49 708M16 718V743L40 757V780M40 757L49 751M708 659V682L728 671L746 682M708 682V711L730 723M707 737L715 742L733 732') +
  // Memory housing, strength dial, and the two circular embossings
  // immediately above and below the influence track.
  dark('M163 32V13H262V95H185L160 70M175 24H251V84H189L175 70Z M0 955C19 942 39 937 65 937C121 937 163 973 163 1023V1050') +
  light('M167 31V17H258V90H187L165 68M178 28H247V81H191L178 68ZM0 951Q27 934 66 934C105 934 134 950 151 976') +
  line('#1b1920', .26, 2.4, [60, 52, 42].map(r => ring(719, 556, r)).join('') +
    'M723 972Q741 974 751 982M728 983Q742 985 752 995M656 1008Q650 1031 659 1051M665 1019Q663 1037 671 1051M730 1010A18 18 0 1 1 702 1021') +
  light([56, 48, 39].map(r => ring(719, 556, r)).join('') +
    ring(719, 545, 9) + ring(707, 567, 9) + ring(732, 567, 9) +
    'M728 977Q741 978 753 989M661 1013Q657 1030 664 1051M727 1012A14 14 0 1 1 706 1023') +
  line('#15151f', .37, 2.1, 'M52 932V574Q52 546 74 546H649M696 649V735M152 984H652M170 1025H647') +
  light('M55 928V575Q55 549 74 549H645M691 643V737M154 978H652M167 1027H647M8 1034H120V1044H16M0 1017H32V1027H0M0 996H12V1009H0')

// Faction-specific dividers between subtype and rules. Their left
// anchor moves with the card type; the etched patterns keep their scale.
const dividerOrigin: Record<string, [number, number]> = {
  event: [75, 710], program: [73, 615], resource: [44, 564], hardware: [96, 670],
}
const divider: Record<string, string> = {
  criminal: line('#34536e', .38, 2, 'M0-7H178M0-4H178M11 0H567M0-2V2H6V-2Z') +
    line('#fff', .66, 1.3, 'M10 2H567M0-2H177'),
  anarch: line('#68321b', .26, 2, 'M2 0H80L88-9M137 0H570') +
    '<path transform="skewX(-42)" stroke="#884422" stroke-opacity=".23" stroke-width="4.8" stroke-dasharray="11 5.25" d="M85-6H564"/>' +
    light('M136 2H566M3 2H78'),
  shaper: line('#5d7432', .22, 1.6, ring(6, -3, 6) + 'M12-7H59V1H12M79-7H136V1H79ZM155-7H214V1H155ZM233-7H292V1H233ZM480-7H310V1H480'),
  neutral_runner: line('#64707c', .26, 1.7, 'M1-7H163L166-4H568M1 1H568'),
  sunny_lebeau: line('#737176', .33, 1.7, 'M-14-6H490L494-2H574M27 0H572'),
  apex: line('#797774', .32, 2, 'M-4 0H575M0-5H295L299-2M314-2L317-5H397'),
  adam: line('#84744b', .24, 1.7, 'M1-6H85L90 2H53M96-6H126L131 2H103M138-6L143 2H203M223 3L234-6H413L419-2H567'),
}

function underline(c: Card) {
  const point = dividerOrigin[c.type], d = divider[c.faction]
  return point && d ? `<g transform="translate(${point[0]} ${point[1]})">${d}</g>` : ''
}

const identity =
  // The faction emblem at the right and the circuit behind the portrait
  // vary by faction. Trace the shared title strips and lower panel only.
  dark('M184 17L237 71H603M310 81L340 113H673') +
  light('M189 17L238 66H603M316 81L342 107H670') +
  dark('M78 974V786L69 777V756H135V765H160L184 742H245V735H268L276 742H294V734H450V742H468L477 735H497V742H562L585 765H612V756H674V777L667 785V880') +
  light('M73 969V784M75 751H136M138 759H157L182 737H242M299 730H447M502 737H564L587 759H610M616 751H673')

const trim: Record<string, string> = { identity, hardware, resource, event, program }

export function runnerRails(c: Card, code: string) {
  const cost = c.type === 'identity' ? '' :
    (scannedDesign(c).cost !== c.cost ? costPlate : '') +
    '<g opacity=".86">' + creditDial + runnerCost(c, code) + '</g>'
  // Only the smaller brass dial appears on the full-bleed event.
  if (code === '23100')
    return '<g fill="none" stroke-linejoin="round" transform="scale(.4 .399048) translate(75.4 74) scale(.7745) translate(-84 -92)">' + cost + '</g>'
  const { sx, sy, x, y } = runnerRegistration(c, code)
  const metal = c.type === 'event' && ['neutral_runner', 'apex', 'adam'].includes(c.faction)
  const crown = c.type === 'event' ? eventCrown(c) : ''
  const inner = metal ? metalEvent : trim[c.type]
  if (!inner) throw Error('Unknown Runner bezel: ' + code)
  // Apex uses translucent light panels. Preserve their softer outlines.
  return `<g fill="none" stroke-linejoin="round" transform="translate(${x} ${y}) scale(${sx * .4} ${sy * 419 / 1050})">` +
    (c.faction === 'apex' ? '<g opacity=".45">' + inner + crown + '</g>' : inner + crown) +
    underline(c) + (c.type === 'program' ? programInk(c, code) : '') + cost + '</g>'
}

// Fine circuit paths on the tinted paper. Draw these *after* the
// replacement paper so patterns continue across the edge of each
// text box. The low opacity retains the grain of the original print.
const compass = 'M14-52L4-14M15 4L52 14M-4 15L-14 52M-51-14L-14-4' +
  'M3-38A38 38 0 0 0-32-20L-38-22A44 44 0 0 1 5-44Z M38 3A38 38 0 0 0 17-34L19-40A44 44 0 0 1 44 5Z ' +
  'M34 17A38 38 0 0 1 7 37L12 42A44 44 0 0 0 40 19Z' + ring(0, 0, 7)

const eventCircuits: Record<string, string> = {
  criminal: 'M708 689L716 720A32 32 0 1 1 739 681Z M697 702A17 17 0 1 1 723 685M713 741L752 701M731 750L752 730M689 758V797M689 890V962' +
    'M0 863H23V823M0 889H41V903H0M23 866V888M0 915H30V928H0M0 941H32V953H0M22 954V972',
  anarch: 'M690 671V650H711ZM691 685L726 650H738L692 696H690ZM705 696L751 650M720 696L752 664M737 696L752 681M751 721L727 744' +
    'M694 742A17 17 0 1 1 722 738M699 741A12 12 0 1 1 716 739' +
    'M0 747A58 58 0 0 1 57 809H52A53 53 0 0 0 0 753M0 761A44 44 0 0 1 0 849' +
    'M6 842L6 850M18 890L16 926H55V932H17M24 891H45L53 909H24ZM16 938H54Q50 969 31 989',
  shaper: 'M708 741V671H760M690 837V717H760M14 779V761L7 755V730L33 710L45 717V741L20 761H14M0 782H48V789H0M0 799H59V805H0M0 819H59V825H8V841H36V847H0',
  neutral_runner: 'M694 674h6v21h-6ZM708 663h7v32h-7ZM723 652h8v43h-8ZM685 706H739V744M731 752L754 729M704 951V990M711 953V990M737 962V990' +
    'M0 746a58 58 0 1 1 0 116M0 753a51 51 0 1 1 0 102M0 763a41 41 0 1 1 0 82M0 898H29V922H0M0 958H31',
  sunny_lebeau: 'M681 639V964M688 642V961M688 683H750M693 757V698L749 738M694 699L717 739M695 698L740 748M33 673V985M24 767V883',
  adam: 'M751 660H689V680L706 696V719L690 736V756M739 679V714M690 811V919M39 661V682L22 697V719L39 736V759L22 775V797L39 814V917L0 956M52 766V800M52 844V930M52 949V989',
  apex: 'M717 642V682L691 697V743L695 747M716 682L750 701M718 681L735 670L750 679M684 903V951L698 959M0 748H56M0 768H49V774H0M0 771H23L46 785V825L10 847L0 841M0 915H45V923H0M10 859V901L29 913V954L0 972',
}

const resourceCircuits: Record<string, string> = {
  criminal: 'M441 488V540H452V489M461 490V540H473V492M491 493V550H503V495M517 496V532H530V498M503 532H566M556 531V503' +
    'M574 986V901H614M587 986V906H594V986M609 987V902M512 984V973L480 976A32 32 0 1 1 542 984M495 974A17 17 0 0 1 528 969' +
    'M0 890H35V903H0M0 915H27V927H0M0 943H27V952',
  anarch: 'M0 624Q22 636 24 667H19Q18 648 0 633M1 749H10L17 768H0M0 782H21V788H0M0 794H21Q16 822 0 839',
  shaper: 'M0 618L8 614L19 624V650L0 664M0 684H23V690H0M0 703H35V709H0M0 723H35V729H0M618 599H631M618 599V828M603 644H630',
  sunny_lebeau: 'M21 499V951M12 737V860M608 536V982M615 537V987M616 656H634M617 667L631 682',
  adam: 'M632 600H615V620L633 638M632 659L615 678V696L632 714M632 739L615 757V857L632 874M23 709V740M23 780V868M23 886V952',
  apex: 'M632 577L613 588V627L632 638M614 627L598 636M633 714L603 697M633 826L624 822L597 837M633 919L624 924L603 911M0 694H53M0 714H49V722H0M22 716L45 729V771L9 792M0 862H45V870H0M9 810V845L29 861V903L0 919',
}

const hardwareCircuits: Record<string, string> = {
  anarch: 'M0 857H15V919M23 853H37V888H76V895H38V900H74Q72 918 64 931M43 852H65L73 872H43Z',
  neutral_runner: 'M0 883H78V937H67M57 830H78V783',
  sunny_lebeau: 'M689 615V968M695 618V745M41 814V910',
  adam: 'M711 660H690V681L706 697V719L690 734V754M690 813V918M39 820V917M53 845V920',
  apex: 'M709 637L691 646V689L709 700M681 850V898L694 905M0 862H45V870H0M10 820V847L29 862V901L0 919',
}

const circuitTints: Record<string, string> = {
  criminal: '#0d446c', anarch: '#833310', shaper: '#4e6611',
  adam: '#9d7405', sunny_lebeau: '#78727e', apex: '#4e4647', neutral_runner: '#414a54',
}

// The Criminal event badge straddles a blue circuit bed and the dark
// footer. The scan's soft white halo shows especially at this join.
// Restore the shared metal underneath the badge, tapering into the
// printed grain to the left, above the last socket and along the foot.
const blueMount =
  '<defs><linearGradient id="fadeMount" gradientUnits="userSpaceOnUse" x1="640" x2="667">' +
    '<stop stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff"/></linearGradient>' +
  '<mask id="mount" maskUnits="userSpaceOnUse" x="640" y="932" width="120" height="100">' +
    '<path fill="url(#fadeMount)" d="M640 932H760V1020H735V1032H640Z"/></mask>' +
  '<linearGradient id="blueFoot" x2="0" y2="1">' +
    '<stop stop-color="#afd1e4" stop-opacity="0"/><stop offset=".18" stop-color="#afd1e4"/>' +
    '<stop offset=".58" stop-color="#bcdae8"/><stop offset=".59" stop-color="#e1eff4"/>' +
    '<stop offset=".60" stop-color="#192c37"/><stop offset=".65" stop-color="#33404a"/>' +
    '<stop offset=".69" stop-color="#172d37"/><stop offset=".9" stop-color="#203742"/>' +
    '<stop offset="1" stop-color="#4e5d66" stop-opacity="0"/></linearGradient>' +
  '<linearGradient id="blueStep"><stop stop-color="#c0ddee"/>' +
    '<stop offset=".65" stop-color="#9cc6d9"/><stop offset=".91" stop-color="#6b99b2"/>' +
    '<stop offset="1" stop-color="#38627b"/></linearGradient></defs>' +
  '<g mask="url(#mount)" opacity=".9">' +
    '<path fill="url(#blueFoot)" d="M640 932H760V1032H640Z"/>' +
    '<path fill="#6ea6c6" fill-opacity=".53" d="M718 950H760V990H727L710 972Z"/>' +
    '<path fill="url(#blueStep)" d="M689 962L723 948V974H716V979H689Z"/>' +
    line('#294d65', .78, 1.8, 'M689 937V962L723 948V974H716L725 991') +
    line('#f5fbff', .79, 1.5, 'M689 964L721 951V972H717M726 968H760M734 978H760') +
    line('#477491', .43, 1.8, 'M726 966H760M733 976H760M726 994L731 1012') +
  '</g>'

export function runnerCircuit(c: Card, code: string) {
  if (code >= '26000' || code === '23100' || c.side !== 'runner' || c.type === 'identity') return ''
  const { type, faction } = c
  const panels = type === 'event' ? eventCircuits : type === 'resource' ? resourceCircuits : type === 'hardware' ? hardwareCircuits : undefined
  const pattern = panels?.[faction]
  const tint = circuitTints[faction]
  let ink = pattern ? line(tint, .23, 2.2, pattern) : ''
  if (type === 'resource') ink +=
    dark('M701 745V724Q701 717 709 717H758M723 954V993M739 960V997') +
    light('M707 741V722H755M728 954V993M743 961V998')
  // A narrow metallic step joins the track to the faction emblem.
  if (faction === 'criminal' && type === 'event') ink += blueMount
  else if (faction !== 'neutral_runner') ink +=
    '<linearGradient id="tail"><stop stop-color="#f9f4ed"/>' +
    `<stop offset=".75" stop-color="${tint}" stop-opacity=".36"/>` +
    '<stop offset="1" stop-color="#111525"/></linearGradient>' +
    '<path fill="url(#tail)" opacity=".72" d="M689 962L723 948V974H716V981H689Z"/>' +
    line(tint, .56, 1.8, 'M723 951V974H716V977M689 962L717 951') +
    light('M721 952V972H716M689 964L718 953')
  if (faction === 'criminal' && type !== 'program') {
    const at = type === 'event' ? '8 779' : type === 'resource' ? '-6 775' : '28 895'
    // The screw interrupts the bottom of the hardware compass.
    const clip = type === 'hardware' ? ' clip-path="url(#aboveScrew)"' : ''
    if (clip) ink += '<clipPath id="aboveScrew"><path d="M-52-60H55V57L20 25H-52Z"/></clipPath>'
    ink += `<g transform="translate(${at})"${clip}>` + line(tint, .23, 2.2, compass) + '</g>'
  }
  if (!ink) return ''
  const { sx, sy, x, y } = runnerRegistration(c, code)
  return `<g fill="none" stroke-linejoin="round" transform="translate(${x} ${y}) scale(${sx * .4} ${sy * 419 / 1050})">${ink}</g>`
}
