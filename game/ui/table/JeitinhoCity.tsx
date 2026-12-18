import { useId } from 'react'

const lamps = 'M-715 -335h367 M-303 -335H75 M120 -335H540 M583 -335H820'
const trails = 'M-828 46h268 M-321 32h99 M151 62h452 M680 62h189 M-850 184h633 M277 159h356'

// A single static view through the train windows. The two banks of the
// cut use identical scenery, including in the narrow portrait crop.
export function JeitinhoCity() {
  const id = useId()
  return <svg width="100%" height="100%" viewBox="-800 -500 1600 1000" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
    <defs>
      <linearGradient id={id + 'glass'} x2="0" y2="1">
        <stop stopColor="#040818" stopOpacity=".8" />
        <stop offset=".5" stopColor="#6fcaff" stopOpacity=".05" />
        <stop offset=".74" stopColor="#0bdacc" stopOpacity=".22" />
        <stop offset="1" stopColor="#040917" />
      </linearGradient>
      <linearGradient id={id + 'trim'}>
        <stop stopColor="#145368" />
        <stop offset=".24" stopColor="#37afad" />
        <stop offset=".29" stopColor="#0b2839" />
        <stop offset="1" stopColor="#030716" />
      </linearGradient>
      <g id={id + 'spire'}>
        <path fill="#08152a" d="M0 0V-370L24 -387V-423L45 -435H65V-403H79V-302L108 -284V0Z" />
        <path fill="#15415a" d="M0 0V-370L45 -390V0Z M24 -387V-423L45 -435V-398Z M69 -300H75V0H69Z" />
        <path stroke="#54adcb" strokeDasharray="2 7 1 5 3 7 1 29" strokeWidth="28" opacity=".56" d="M24 -363V0M92 -269V0" />
        <path fill="none" stroke="#54eef7" strokeWidth="2" d="M2 -340V-369L42 -388 M52 -420V-225L61 -217V-80 M102 -275V-208 M30 -426V-464" />
        <path stroke="#ff9460" strokeDasharray="9 3 4 7" strokeWidth="4" d="M58 -355V-312M19 -282H44M9 -251H31M78 -169H108M70 -181H94M30 -465V-471" />
      </g>
      <g id={id + 'stack'}>
        <path fill="#08122a" d="M-3 0V-277L8 -295V-420H82L101 -401V0Z" />
        <path fill="#204357" d="M69 -391H98V0H69Z M10 -418H80L94 -406H10Z" />
        <path stroke="#28708a" strokeWidth="46" strokeDasharray="3 6 3 6 3 6 3 24" d="M39 -386V0" />
        <path stroke="#77d5fc" strokeWidth="3" d="M21 -396H100 M26 -293H56 M19 -282H48 M15 -201H50 M15 -192H46" />
        <path fill="#ff975c" d="M84 -371H94L80 -355V-365Z M94 -355V-338H80Z M83 -327H91V-270H83Z" />
      </g>
      <g id={id + 'post'} transform="skewX(-14)">
        <path fill="#050b19" d="M-102 -313H73L28 -259V209L81 290H-98L-43 227V-243Z" />
        <path fill={`url(#${id}trim)`} d="M-62 -293H44L14 -255V239L36 276H-60L-34 229V-254Z" />
        <path fill="none" stroke="#67cacc" strokeWidth="3" d="M-67 -271L-47 -246V223L-69 257 M32 -202V50" />
        <path stroke="#ff9568" strokeWidth="5" strokeDasharray="31 5 4 6" d="M-5 -196V-109" />
      </g>
    </defs>
    <g transform="rotate(4)">
      <path fill="#15445e" d="M-900 80H-748V-189L-682 -219V-147H-583V-41H-542V-191H-461V-91H-369V-220L-287 -193V-130H-183V-37H-65V-159H13V-207H33V-147H77V18H153V-181H216V-30H307V-195H328V-217H392V-125H498V-34H571V-122L622 -144H739V-54H900V283H-900Z" />
      {[[-854, .91], [-697, 1.35], [-483, .83], [-374, 1.12], [-248, .93], [-156, 1.2], [69, .83], [157, 1.03], [280, .88], [335, 1.32], [508, 1.1], [638, .84], [707, 1.33]].map(([x, s], i) =>
        <use key={x} href={'#' + id + (i % 3 === 1 ? 'stack' : 'spire')}
          transform={`translate(${x} 300) scale(${s})` + (i % 2 ? ' translate(108) scale(-1 1)' : '')} />)}
      <path fill="#050e22" d="M-900 97L-611 58H-236V119H-146V89H82V61H178V114L375 85H521V35L712 5H900V300H-900Z" />
      <path stroke="#f39363" strokeDasharray="20 8 3 12 50 40" strokeWidth="3" d="M-812 103H-270 M-539 111H-237 M418 113H850 M574 101H814" />
      <path stroke="#12ffff" strokeWidth="16" opacity=".18" d={trails} />
      <path stroke="#acffef" strokeWidth="3" d={trails} />
      <path stroke="#bbf7ff" opacity=".6" d="M-351 -113h217 M-327 -109h110 M112 -113h269 M-248 44H11 M53 140H728 M162 132H331 M-691 155H-322 M-732 168H-259 M532 -85h263" />
      <path fill={`url(#${id}glass)`} d="M-900 -280H900V280H-900Z" />
      <path fill="#a4eaff" opacity=".075" d="M-216 -275H-181L-574 267H-627Z M250 -271H352L-14 265H-110Z M374 -274H387L22 267H10Z M868 -261L500 263H579L900 -187Z" />
      <path stroke="#99cdd7" opacity=".39" d="M-304 -165l-89 61 M-296 -162l-23 16 M-678 4l-39 26 M-72 -239l-125 87 M-172 -23l-126 86 M182 -259l-42 29 M312 -55l-129 91 M479 -214l-55 38 M265 -13l-38 26 M725 -90l-78 52 M664 -169l-105 73 M542 5l-65 46" />
      <path fill="#040b18" d="M-900 -580H900V-275H-900Z M-900 265H900V580H-900Z" />
      <path fill="#113246" d="M-900 -495H900V-447H-900Z M-900 -374H900V-301H-900Z M-900 279H900V304H-900Z" />
      <path stroke="#68b3c5" strokeWidth="2" d="M-900 -447H900 M-900 -280H900 M-900 271H900" />
      <use href={'#' + id + 'post'} x="-535" /><use href={'#' + id + 'post'} x="449" />
      <path d={lamps} stroke="#4df5ff" strokeWidth="46" opacity=".14" />
      <path d={lamps} stroke="#81fdf7" strokeWidth="11" />
      <path d={lamps} stroke="#ebffff" strokeWidth="5" />
      <path fill="#080f24" stroke="#193649" strokeWidth="9" d="M-900 179L-534 257 -452 356 -419 580H-900Z M900 132L537 203 488 287 291 319 223 396 181 580H900Z" />
      <path fill="none" stroke="#499091" strokeWidth="4" d="M-812 213L-561 269 -482 350 M900 152L562 218 507 305 308 336 242 411" />
    </g>
  </svg>
}
