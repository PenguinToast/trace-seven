import { useId } from 'react'

const edge = 'M7 0L21 45 8 58 12 81 4 99 27 167 11 158 5 204 17 213 11 257 24 280 6 316 14 351 22 345 10 410 5 426 21 455 12 464 27 515 8 539 14 572 4 600'
const stone = edge + 'H800V0Z'
const veins = [
  'M11 81L58 110 81 100 153 134 251 103 330 111',
  'M12 257L66 274 143 247 166 256 218 244 316 263 403 232',
  'M14 351L77 329 99 296 143 247 M77 329L121 349 207 326',
  'M11 410L52 414 97 460 156 452 208 482 304 458 M27 515L51 493 62 497 97 460',
].join(' ')

// Rotate the opposing strata so the fault branches differently on each bank.
export function BoreStrata({ right }: { right: boolean }) {
  const id = useId()
  return <svg width="100%" height="100%" viewBox="0 0 800 600" preserveAspectRatio="none" aria-hidden="true">
    <defs>
      <linearGradient id={id + 'heat'} gradientUnits="userSpaceOnUse" x2="800">
        <stop stopColor="#ff913d" />
        <stop offset=".05" stopColor="#d34524" stopOpacity=".6" />
        <stop offset=".16" stopColor="#8f2733" stopOpacity=".26" />
        <stop offset=".32" stopColor="#070f19" stopOpacity="0" />
        <stop offset=".88" stopColor="#070f19" />
      </linearGradient>
      <linearGradient id={id + 'fire'} gradientUnits="userSpaceOnUse" x2="405">
        <stop stopColor="#fff5aa" />
        <stop offset=".27" stopColor="#ff9b32" />
        <stop offset=".56" stopColor="#f24025" />
        <stop offset="1" stopColor="#ba243b" stopOpacity="0" />
      </linearGradient>
    </defs>
    <g transform={right ? undefined : 'translate(800 600) scale(-1 -1)'} strokeLinejoin="bevel">
      <path fill="#0f1c30" d={stone} />
      <path fill="#20324a" d="M7 0H194L158 53 251 103 153 134 81 100 58 110 21 45Z M27 167L153 134 342 169 517 131 460 182 218 244 166 256 143 247 66 274 17 213Z M24 280L66 274 143 247 77 329 14 351Z M22 345L77 329 121 349 207 326 365 357 696 288 544 407 271 393 156 452 97 460 52 414 10 410Z M27 515L97 460 156 452 208 482 273 561 121 572 4 600 14 572Z" />
      <path fill="#354763" d="M7 0H107L21 45Z M27 167L153 134 342 169 171 149 56 191Z M24 280L66 274 143 247 55 310Z M22 345L77 329 121 349 59 345 10 410Z M121 349L207 326 365 357 232 342 158 361Z M27 515L97 460 156 452 103 474 63 533Z" />
      <path fill="#09121f" d="M81 100L158 53 251 103 182 77 153 134Z M342 169L251 103 397 121 582 32 800 59 461 126Z M66 274L171 149 140 224 218 244 143 247Z M99 296L218 244 316 263 558 184 405 277 233 259Z M52 414L121 349 94 407 271 393 156 452 97 460Z M208 482L304 458 505 490 800 393 547 511 265 489 273 561Z M8 539L63 533 184 500 149 549 14 572Z" />
      <path fill="none" stroke="#7699b9" strokeOpacity=".33" d="M107 0L66 61 81 100 M277 0L158 53 226 84 M56 191L171 149 351 177 517 131 M99 296L171 270 218 280 276 269 M158 361L232 342 372 362 638 303 M63 533L184 500 149 549 M150 600L273 561 500 575" />
      <path fill={`url(#${id}heat)`} d={stone} />
      <g fill="none" stroke={`url(#${id}fire)`}>
        <path d={veins} strokeWidth="11" strokeOpacity=".14" />
        <path d={veins} strokeWidth="2" />
        <path d="M58 110L54 141 42 153 M66 274L76 250 71 231 109 189 M218 244L238 209 275 195 M121 349L91 362 86 384 M156 452L172 419 200 410 M51 493L45 468" strokeOpacity=".7" />
        <path d={edge} stroke="#ff5424" strokeWidth="8" />
        <path d={edge} strokeWidth="2.6" />
      </g>
      <path fill={`url(#${id}fire)`} d="M12 81L44 101 12 88Z M11 249L66 274 11 257Z M143 247L89 315 130 252Z M14 351L77 329 22 357Z M52 414L97 460 91 462Z M27 506L51 493 27 515Z" />
    </g>
  </svg>
}
