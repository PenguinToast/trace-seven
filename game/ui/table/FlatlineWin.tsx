import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { finaleMs } from './boundaryPolicy.ts'
import { cardFlight } from './cardFlight.ts'
import { drawAccent, type PlayAccent } from './playAccent.ts'
import { playDesign } from './playDesigns.ts'
import { wreck } from './blastRadius.ts'
import type { VictoryView } from './VictoryStage.tsx'
import './flatlineWin.css'

const beat = 'M0 92H122q9 0 14-9t15 5l5 4h24l5 12 11-53 7 72 12-31h21q14-25 26 0H348q10 0 15-14t17 9l7 5h26l9 19 13-99 12 150 14-99 9 29h40q19-41 35 0H900'

// A lethal play has no separate card flight. Light the source illustration
// as the pulse peaks, then let it die down before the receipt appears.
function FatalPrint({ art, accent, span }: { art: string; accent: PlayAccent; span: number }) {
  const print = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const { fx, layer, moves } = cardFlight('fatalGlow')
    const ms = finaleMs('flatline')
    drawAccent(accent, layer, (el, frames) => fx(el, frames, ms * span, ms * .12))
    print.current!.append(layer)
    return () => { for (const move of moves) move.cancel(); layer.remove() }
  }, [accent, span])
  return <div className="fatalPrint" ref={print}><img src={art} alt="" /></div>
}

export function FlatlineWin({ view, choices }: VictoryView) {
  const art = useCardArt()
  const { t, title } = useLanguage()
  // Fatal attribution is already filtered per viewer by the transcript.
  // Never infer a source from earlier hits, hands, or the final board.
  const id = view.flatline?.kind === 'damage' && view.flatline.source
  const source = id && Object.hasOwn(cards, id) ? cards[id] : undefined
  const blast = id === 'measured_response' && choices?.corp?.measured_response === 'Blast radius'
  const accent = blast ? wreck()
    : id === 'end_of_the_line' ? playDesign(id, choices?.corp?.[id]) : undefined
  return <>
    <div className="fatalWash" />
    <div className="victoryHero fatalMonitor">
      {source && <div className="fatalSource" data-blast={blast || undefined}>
        {accent
          ? <FatalPrint art={art(source.art)} accent={accent} span={blast ? .78 : .54} />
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
