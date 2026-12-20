import { cardLabel } from '../cards/names.ts'
import { cards } from '../../catalog.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { BoreStrata } from './BoreStrata.tsx'
import './boreholeWin.css'

export function BoreholeWin() {
  const source = cards.superdeep_borehole
  const art = useCardArt()(source.art)
  const title = cardLabel(useLanguage().card(source).title)
  return <>
    <div className="boreBank"><BoreStrata right={false} /></div>
    <div className="boreBank east"><BoreStrata right /></div>
    <div className="boreRing" />
    <svg className="boreEmbers" viewBox="-200 -200 400 400">
      <path fill="#ffb739" d="M-24-172l8 53-10-34z M93-130l-22 34 25-29z M-156-56l42 16-26-14z M126 63l-44-22 21 15z M-81 120l25-35-17 32z M32 175l-10-49 14 44z M-108 33l-24 6 11 1z M152-20l-19 7 12-1z"/>
      <path fill="#fff3be" d="M-105-129l30 34-18-25z M-5-133l3 6-4 3z M48-147l-12 36 13-29z M-127-35l5 1-2 3z M167-66l-49 17 32-8z M122 27l4-1 2 4z M-168 87l46-27-28 13z M86 124l-21-34 14 15z M-41 161l10-44-12 34z M-23 133l4-4 1 6z"/>
    </svg>
    <div className="victoryHero boreHero">
      <img src={art} alt={title} />
      <span className="boreCounter"><StatGlyph kind="badPub" /><b>1</b><b>0</b></span>
      <strong className="victoryCaption">{title}</strong>
    </div>
  </>
}
