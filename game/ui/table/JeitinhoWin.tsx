import { cardLabel } from '../cards/names.ts'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { JeitinhoCity } from './JeitinhoCity.tsx'
import { knifePrint } from './switchblade.ts'
import './jeitinhoWin.css'

// Two glancing strokes, then a cut along the seam of the two city panes.
// Draw the impact behind the cards so the three scored copies stay legible.
function Cuts() {
  return <>
    <svg className="jeitinhoStroke" viewBox="-500 -300 1000 600" preserveAspectRatio="none">
      <path fill="#4bfff394" d="M-500-286Q-140 8 476 236Q-38 96-500-286 M-371-191L-225-105-422-259Z M-24 25L208 147 126 111Z"/>
      <path fill="#f8fffe" d="M-470-261Q-30 88 475 237Q-100 68-470-261 M-209-81L-85-10-166-48Z M85 106L407 235 260 169Z"/>
      <path fill="#ffab65" d="M-307-138L-194-70-284-120 M281 165L442 227 362 203"/>
    </svg>
    <svg className="jeitinhoEdge" viewBox="0 0 1000 600" preserveAspectRatio="none">
      <g transform="matrix(1 -.132 0 1 0 366)">
        <path fill="#49deff5e" d="M0-5L132-3 240-11 182-4 692-7 951-17 880-6 1000-10V8L109 3 0 18Z" />
        <path fill="#55fffe" d="M0-2L235-1 743-5 624-1 1000-4V3L229 1 100 5 164 2 0 4Z" />
        <path fill="#fffce1" d="M0 0L816-3 1000 0 587 3Z M600 15L979 5 733 16Z M0-3L340-22 203-11Z" />
      </g>
    </svg>
    <svg className="jeitinhoGlass" viewBox="-500 -300 1000 600" preserveAspectRatio="none">
      <path fill="#7afffc63" d="M-288 25l-60-59 91 32z M-250-77l-127-137 143 110z M-217 171l-83 85 37-100z M172-110l72-127-9 101z M205 117l108 87-40-89z M374-106l118-76-93 91z M338 71l151 63-68-44z M59 188l51 98-10-78z" />
      <path fill="#ccffff" d="M-348-34l76 27-49-14 M-377-214l127 137-55-64 M-262 156l-38 100 34-78 M244-237l-72 127 34-52 M205 117l108 87-93-69 M492-182l-118 76 86-49 M338 71l151 63-91-33 M59 188l51 98-17-40" />
      <path fill="#6bfff7" d="M-111-259l49 97-18-25 M-469 216l198-110-171 99 M-407-77l136 57-114-44 M-72 249l39-62-25 55 M185-192l80-105-47 57 M415 242l-148-102 120 76 M467-94L348-53 405-77Z M22-223l5-16 2 19z" />
      <path fill="#ffc889" d="M-459 88l152-31-95 26 M-238-151l47 33-31-16 M-314 138l-62 29 48-29 M300-72l50-42-14 18 M163-217l-16 41 14-28 M229-111l4-8 3 8z M-243 124l12-3-6 6 M354 49l36 10-25-3"/>
    </svg>
  </>
}

export function JeitinhoWin() {
  const art = useCardArt()(cards.jeitinho.art)
  const title = cardLabel(useLanguage().title(cards.jeitinho))
  return <>
    <div className="jeitinhoUpper"><JeitinhoCity /></div>
    <div className="jeitinhoLower"><JeitinhoCity /></div>
    <Cuts />
    <div className="victoryHero jeitinhoScore">
      <img className="jeitinhoFirst" src={art} alt="" />
      <img className="jeitinhoSecond" src={art} alt="" />
      <svg className="jeitinhoBlade" viewBox="-45 -12 92 24">
        {knifePrint().map(({ d, fill, stroke, width }, i) =>
          <path key={i} d={d} fill={fill} stroke={stroke} strokeWidth={width} />)}
      </svg>
      <img className="jeitinhoThird" src={art} alt="" />
      <strong className="victoryCaption">{title}<span><i /><i /><i /></span></strong>
    </div>
  </>
}
