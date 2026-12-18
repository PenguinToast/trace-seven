import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { finaleMs } from './boundaryPolicy.ts'
import { cardFlight } from './cardFlight.ts'
import { drawAccent } from './playAccent.ts'
import { polarNight } from './polarNight.ts'
import type { VictoryView } from './VictoryStage.tsx'
import './flatlineWin.css'

const beat = 'M0 92H122q9 0 14-9t15 5l5 4h24l5 12 11-53 7 72 12-31h21q14-25 26 0H348q10 0 15-14t17 9l7 5h26l9 19 13-99 12 150 14-99 9 29h40q19-41 35 0H900'

// A lethal play has no separate card flight. Light the source illustration
// as the pulse peaks, then let it die down before the receipt appears.
function PolarHit({ art }: { art: string }) {
  const print = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const { fx, layer, moves } = cardFlight('fatalGlow')
    const ms = finaleMs('flatline')
    drawAccent(polarNight(), layer, (el, frames) => fx(el, frames, ms * .54, ms * .12))
    print.current!.append(layer)
    return () => { for (const move of moves) move.cancel(); layer.remove() }
  }, [])
  return <div className="fatalPrint" ref={print}><img src={art} alt="" /></div>
}

export function FlatlineWin({ view, choices }: VictoryView) {
  const art = useCardArt()
  const { t, title } = useLanguage()
  // Fatal attribution is already filtered per viewer by the transcript.
  // Never infer a source from earlier hits, hands, or the final board.
  const id = view.flatline?.kind === 'damage' && view.flatline.source
  const source = id && Object.hasOwn(cards, id) ? cards[id] : undefined
  return <>
    <div className="fatalWash" />
    <div className="victoryHero fatalMonitor">
      {source && <div className="fatalSource">
        {id === 'end_of_the_line' && choices?.corp?.end_of_the_line === 'Polar night'
          ? <PolarHit art={art(source.art)} />
          : <img src={art(source.art)} alt="" />}
        <b>{title(source)}</b>
      </div>}
      <div className="fatalTrace">
        <svg viewBox="0 0 900 184" preserveAspectRatio="none" fill="none" strokeLinejoin="round">
          <path d={beat} stroke="#4bffc9" strokeOpacity=".09" strokeWidth="18" />
          <path d={beat} stroke="#58ffe1" strokeOpacity=".37" strokeWidth="8" />
          <path d={beat} stroke="#b9fff9" strokeWidth="3.4" />
        </svg>
        <div className="fatalSilence" />
        <div className="fatalLight" />
      </div>
      <strong className="victoryCaption">{t('Flatline')}</strong>
    </div>
  </>
}
