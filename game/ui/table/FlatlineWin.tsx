import { cardLabel } from '../cards/names.ts'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { finaleMs } from './boundaryPolicy.ts'
import { FinalePrint } from './FinalePrint.tsx'
import { kineticTiming, orbitalFatal } from './kineticStrike.ts'
import { playDesign } from './playDesigns.ts'
import { wreck } from './blastRadius.ts'
import type { VictoryView } from './VictoryStage.tsx'
import './flatlineWin.css'

const beat = 'M0 92H122q9 0 14-9t15 5l5 4h24l5 12 11-53 7 72 12-31h21q14-25 26 0H348q10 0 15-14t17 9l7 5h26l9 19 13-99 12 150 14-99 9 29h40q19-41 35 0H900'

export function FlatlineWin({ view, choices }: VictoryView) {
  const art = useCardArt()
  const { t, title } = useLanguage()
  // Fatal attribution is already filtered per viewer by the transcript.
  // Never infer a source from earlier hits, hands, or the final board.
  const id = view.flatline?.kind === 'damage' && view.flatline.source
  const source = id && Object.hasOwn(cards, id) ? cards[id] : undefined
  const blast = id === 'measured_response' && choices?.corp?.measured_response === 'Blast radius'
  const strike = id === 'orbital_superiority' && choices?.corp?.orbital_superiority === 'Kinetic strike'
  const accent = blast ? wreck() : strike ? orbitalFatal()
    : id === 'end_of_the_line' ? playDesign(id, choices?.corp?.[id]) : undefined
  return <>
    <div className="fatalWash" />
    <div className="victoryHero fatalMonitor">
      {source && <div className="fatalSource" data-blast={blast || undefined} data-orbital={strike || undefined}>
        {accent
          ? <FinalePrint ms={finaleMs('flatline')} art={art(source.art)} accent={accent} span={blast ? .78 : strike ? kineticTiming.fatalSpan : .54} />
          : <img src={art(source.art)} alt="" />}
        <b>{cardLabel(title(source))}</b>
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
