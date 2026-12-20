import { cardLabel } from '../cards/names.ts'
import { cards as designs } from '../../catalog.ts'
import { memo } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import type { Face, Side } from '../../types.ts'
import { ClickPips, Glyph, Icon } from '../icons.tsx'
import { clickHelp } from './lessonTerms.ts'
import { centrals, discardName, drawOrder, here } from './presentation.ts'
import { discardPile, extraPile, extraPiles } from './piles.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'
import { useTableEvents } from './useTableEvents.ts'
import './handLimit.css'

export function DiscardShortcuts({ sides, controls }: { sides: Side[]; controls: BoardControls }) {
  const { t, title } = useLanguage()
  return <div className="windowTools" aria-live="polite">
    {sides.map(side => {
      const eligible = controls.menu.piles[side]
      const detail = eligible.size === 1
        ? '· ' + cardLabel(title(eligible.values().next().value!))
        : t('· {0} available', { 0: eligible.size })
      return <button key={side} className="pileCue" data-pile-cue={side} aria-haspopup="dialog"
        onClick={() => controls.inspect(discardPile(controls.v, side))}>
        <span>{side === 'corp' ? t('Open Archives') : t('Open heap')} {detail}</span>
        <Glyph name="launch" />
      </button>
    })}
  </div>
}

type ResourceControls = Pick<BoardControls, 'v' | 'editor' | 'lockdown' | 'inspect' | 'open'>

export function ExtraPiles({ side, controls }: { side: Side; controls: ResourceControls }) {
  const { t, quantity, title: printed } = useLanguage()
  const cards = controls.v[side].other.filter(face => face !== controls.lockdown?.face)
  if (!cards.length) return null
  const current = cards.find(f => f.otherZone === 'resolving' && !f.facedown && f.id &&
    designs[f.id]?.subtypes.includes('current'))
  return <div className="extraPiles">
    {current && <Readout className="bare" icon="resolving" data-pile="current"
      label={t('Active current') + ' · ' + printed(current)} localizedLabel help="Inspect this card"
      open={() => controls.inspect({ title: 'Active current', faces: [current], side })}>
      <Icon name="resolving" /><b className="currentTitle">{cardLabel(printed(current))}</b>
    </Readout>}
    {Object.entries(extraPiles).map(([key, { title, short, icon, help }]) => {
      const faces = cards.filter(f => f !== current && extraPile(f) === key)
      if (!faces.length) return null
      return <Readout key={key} className="bare" data-pile={key} icon={icon} help={help}
        localizedLabel label={t(title) + ' · ' + quantity(faces.length, 'card')}
        open={() => controls.editor && key === 'removed'
          ? controls.editor.zone(`${side}Removed`) : controls.inspect({ title, faces, side })}>
        <Icon name={icon} /><span>{t(short)}</span>{faces.length}
      </Readout>
    })}
  </div>
}

// The counts can stay the same while the cards behind them change. Resolve
// a pile against the latest seat view when opened, including on replay seeks.
export function useSeatPiles({ v, editor, inspect, open }: ResourceControls, scored: Record<Side, Face[]>) {
  return useTableEvents({
    score(side: Side) {
      if (editor) return editor.zone(side === 'corp' ? 'corpScored' : 'runnerScored')
      inspect({ title: side === 'corp' ? 'Corp score area' : 'Runner score area', faces: scored[side] })
    },
    hand(side: Side) {
      const runner = side === 'runner'
      if (editor) return editor.zone(runner ? 'grip' : 'hq')
      inspect({ title: runner ? 'Grip' : 'HQ', faces: v[side].hand, side })
    },
    deck(side: Side) {
      const zone = side === 'runner' ? 'stack' : 'rd'
      if (editor) return editor.zone(zone)
      const order = v[side].deckOrder
      if (order) inspect(drawOrder(side === 'runner' ? 'Stack' : 'R&D', order))
      else open(zone)
    },
    discard(side: Side) {
      if (editor) return editor.zone(side === 'runner' ? 'heap' : 'archives')
      inspect(discardPile(v, side))
    },
  })
}

type PileCounts = {
  side: Side
  piles: ReturnType<typeof useSeatPiles>
  handCount: number
  handSize: number
  discardCount: number
  deckCount: number
  openList: boolean
  available: number
  guided: boolean
}

type Clicks = { side: Side; clicks: number; setup?: () => void }

export const ClickReadout = memo(function ClickReadout({ side, clicks, setup, dock }: Clicks & { dock?: boolean }) {
  const { t, locale } = useLanguage()
  return <Readout open={setup} className={dock ? 'clickCount bare' : 'clicks bare'} data-click-side={side} data-label={t('Clicks')} icon="click" localizedLabel
    label={locale === 'en' ? clicks + (clicks === 1 ? ' click remaining' : ' clicks remaining')
      : t('{n} clicks left this turn', { n: clicks })}
    help={clickHelp}>
    <ClickPips remaining={clicks} total={side === 'runner' ? 4 : 3} />
  </Readout>
})

type HandCountProps = Pick<PileCounts, 'side' | 'handCount' | 'handSize' | 'piles'> & { compact?: boolean }
const HandCount = memo(function HandCount({ side, handCount, handSize, piles, compact }: HandCountProps) {
  const { t, quantity } = useLanguage()
  const runner = side === 'runner'
  const hand = runner ? 'Grip' : 'HQ'
  const handIcon = runner ? 'hand' : centrals.hq.icon
  const over = handSize < 0 ? t('Below zero') : handCount > handSize ? t('{0} over', { 0: handCount - handSize }) : ''
  return <Readout className={compact ? 'seatHand bare' : 'bare'} data-pile={compact ? undefined : 'hand'}
    localizedLabel label={t(hand) + ' · ' + quantity(handCount, 'card') + ' · ' + t('Limit') + ' ' + handSize + (over && ' · ' + over)}
    help={runner
      ? 'The Runner’s hand. Discard down to the limit at turn’s end. Taking more damage than cards in the grip causes a flatline.'
      : 'The Corp’s hand. Discard down to the limit at turn’s end. A breach of HQ normally gives the Runner access to one random card from this hand.'}
    icon={handIcon} open={() => piles.hand(side)}>
    <Icon name={handIcon} />
    <span className="handCount" data-over={over ? over : undefined}>
      {handCount}/<span className="handLimit"><span>{handSize}</span></span>
    </span>
  </Readout>
})

export function SeatResources({ clicks, credits, runCredits, setup, ...zones }: PileCounts & Clicks & {
  credits: number; runCredits: number
}) {
  const { t, locale, text } = useLanguage()
  const english = locale === 'en'
  const { side } = zones
  const runner = side === 'runner'
  return <>
    <div className="row">
      <Readout open={setup} className="money bare" data-label={t('Credits')} icon="credits"
        localizedLabel label={text(credits + '₡') + (runCredits ? ' + ' + (english
          ? runCredits + (runCredits === 1 ? ' run credit' : ' run credits')
          : t('Run credits') + ' ' + runCredits) : '')}
        help={runCredits
          ? 'Automatic payments use run credits, including those on the run event, before your credit pool. Bad publicity credits expire when the run ends.'
          : 'Spend credits to pay for cards and abilities. Unspent credits carry over. A basic action trades 1 click for 1 credit.'}>
        <span className="creditPool">{credits}₡</span>
        {runner && <small className="runSlot" aria-hidden="true">
          {!!runCredits && <span className="runPass"><b>{runCredits}₡</b></span>}
        </small>}
      </Readout>
      <HandCount side={side} handCount={zones.handCount} handSize={zones.handSize} piles={zones.piles} compact />
      <ClickReadout side={side} clicks={clicks} setup={setup} />
    </div>
    <ZoneCounts {...zones} />
  </>
}

const ZoneCounts = memo(function ZoneCounts({ side, piles, handCount, handSize, discardCount, deckCount, openList, available, guided }: PileCounts) {
  const { t, quantity, locale } = useLanguage()
  const english = locale === 'en'
  const runner = side === 'runner'
  const deck = runner ? 'Stack' : 'R&D'
  const discard = discardName(side)
  const deckIcon = runner ? 'deck' : centrals.rd.icon
  const discardIcon = centrals.archives.icon
  return (
    <div className="zones">
      <HandCount side={side} handCount={handCount} handSize={handSize} piles={piles} />
      <Readout className={openList ? 'bare openList' : 'bare'} icon={deckIcon} data-pile="deck" localizedLabel
        label={(openList ? t('View opponent decklist') + ' · ' : '') + t(deck) + ' · ' + (english ? quantity(deckCount, 'card') + ' left' : t('{0} remaining', { 0: quantity(deckCount, 'card') }))}
        help={openList ? 'Select this counter to see the starting list and known card locations.' : runner
          ? 'The Runner can keep playing even if their deck is empty.'
          : 'The Corp’s deck. The Corp draws a card at the start of each turn. If the Corp must draw from an empty R&D, the Runner wins.'}
        open={() => piles.deck(side)}>
        <Icon name={deckIcon} />{deckCount}{openList && <Icon name="log" />}
      </Readout>
      <Readout className={'bare' + (available ? ' pileReady' : '')} icon={discardIcon} data-discard={side}
        localizedLabel label={t(discard) + ' · ' + quantity(discardCount, 'card') +
          (available ? ' · ' + (english ? available + ' available' : t('Available') + ' ' + available) : '')}
        help={runner
          ? 'The Runner’s discard pile. Both players can see these cards. Some abilities let the Runner use cards from here again.'
          : 'The Corp’s discard pile. Some cards go here facedown. When the Runner breaches Archives, they turn faceup and the Runner can steal agendas here.'}
        {...here(guided)}
        open={() => piles.discard(side)}>
        <Icon name={discardIcon} />
        {!!available && <span className="readyPileName">{t(discard)}</span>}{discardCount}
      </Readout>
    </div>
  )
})
