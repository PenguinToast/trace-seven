import { cardLabel } from '../cards/names.ts'
import { useLayoutEffect, useRef } from 'react'
import { cards } from '../../catalog.ts'
import { useCardArt } from '../cards/artwork.ts'
import { useLanguage } from '../i18n/language.tsx'
import { finaleMs } from './boundaryPolicy.ts'
import { cardFlight } from './cardFlight.ts'
import { drawAccent, type PlayAccent } from './playAccent.ts'
import type { VictoryView } from './VictoryStage.tsx'
import { diveTiming, winningDive } from './undertow.ts'

export function FinalePrint({ art, accent, ms, span }: { art: string; accent: PlayAccent; ms: number; span: number }) {
  const print = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const { fx, layer, moves } = cardFlight('fatalGlow')
    drawAccent(accent, layer, (el, frames) => fx(el, frames, ms * span, ms * .12))
    print.current!.append(layer)
    return () => { for (const move of moves) move.cancel(); layer.remove() }
  }, [accent, span, ms])
  return <div className="fatalPrint" ref={print}><img src={art} alt="" /></div>
}

// The point receipt still names the stolen agenda. Show the event behind
// the steal only when its resolution is explicitly recorded on that receipt.
export function DiveWin({ view }: VictoryView) {
  const art = useCardArt()
  const { title, t } = useLanguage()
  const stolen = view.agendaWin && cards[view.agendaWin.source]
  return <div className="victoryHero diveWin">
    <FinalePrint art={art(cards.deep_dive.art)} accent={winningDive()} ms={finaleMs('deep_dive')} span={diveTiming.winSpan} />
    {stolen && <strong className="victoryCaption">{t('Stolen')} · {cardLabel(title(stolen))}</strong>}
  </div>
}
