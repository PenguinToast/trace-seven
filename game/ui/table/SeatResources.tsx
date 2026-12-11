import { useLanguage } from '../i18n/language.tsx'
import type { Side } from '../../types.ts'
import { ClickPips, Icon } from '../icons.tsx'
import { centrals, discardName, drawOrder, here } from './presentation.ts'
import { extraPile, extraPiles } from './piles.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'
import './handLimit.css'

export function ExtraPiles({ side, controls }: { side: Side; controls: BoardControls }) {
  const { t, quantity } = useLanguage()
  const cards = controls.v[side].other.filter(face => face !== controls.lockdown?.face)
  if (!cards.length) return null
  return <div className="extraPiles">
    {Object.entries(extraPiles).map(([key, { title, short, icon, help }]) => {
      const faces = cards.filter(f => extraPile(f) === key)
      if (!faces.length) return null
      return <Readout key={key} className="bare" data-pile={key} icon={icon} help={help}
        localizedLabel label={t(title) + ' · ' + quantity(faces.length, 'card')}
        open={() => controls.inspect({ title, faces, side })}>
        <Icon name={icon} /><span>{t(short)}</span>{faces.length}
      </Readout>
    })}
  </div>
}

export function ClickReadout({ side, controls, dock }: { side: Side; controls: BoardControls; dock?: boolean }) {
  const { t, locale } = useLanguage()
  const p = controls.v[side]
  const runner = side === 'runner'
  const clicks = runner ? 4 : 3
  return <Readout open={controls.editor?.setup} className={dock ? 'clickCount bare' : 'clicks bare'} data-click-side={side} data-label={t('Clicks')} icon="diamond" localizedLabel
    label={locale === 'en' ? p.clicks + (p.clicks === 1 ? ' click remaining' : ' clicks remaining')
      : t('{n} clicks left this turn', { n: p.clicks })}
    help={<>{t('Each filled diamond is a click to spend on an action. The {0} normally gets {1} fresh clicks each turn. Unspent clicks expire.',
      { 0: t(runner ? 'Runner' : 'Corp'), 1: clicks })}</>}>
    <ClickPips remaining={p.clicks} total={clicks} />
  </Readout>
}

export function SeatResources({ side, controls, openList }: { side: Side; controls: BoardControls; openList: boolean }) {
  const { t, quantity, locale, text } = useLanguage()
  const english = locale === 'en'
  const { v, menu, zone, guidedPile, inspect, open } = controls
  const p = v[side]
  const runner = side === 'runner'
  const runCredits = runner ? v.run?.credits ?? 0 : 0
  const hand = runner ? 'Grip' : 'HQ'
  const deck = runner ? 'Stack' : 'R&D'
  const discard = discardName(side)
  const handIcon = runner ? 'hand' : centrals.hq.icon
  const deckIcon = runner ? 'deck' : centrals.rd.icon
  const discardIcon = centrals.archives.icon
  const available = menu.piles[side].size

  function handButton(compact: boolean) {
    const over = p.handSize < 0 ? t('Below zero') : p.hand.length > p.handSize ? t('{0} over', { 0: p.hand.length - p.handSize }) : ''
    return <Readout className={compact ? 'seatHand bare' : 'bare'} data-pile={compact ? undefined : 'hand'}
      localizedLabel label={t(hand) + ' · ' + quantity(p.hand.length, 'card') + ' · ' + t('Limit') + ' ' + p.handSize + (over && ' · ' + over)}
      help={runner
        ? 'The Runner’s hand. Discard down to the limit at turn’s end. Taking more damage than cards in the grip causes a flatline.'
        : 'The Corp’s hand. Discard down to the limit at turn’s end. A breach of HQ normally gives the Runner access to one random card from this hand.'}
      icon={handIcon} open={() => controls.editor ? controls.editor.zone(runner ? 'grip' : 'hq') : inspect({ title: hand, faces: p.hand, side })}>
      <Icon name={handIcon} />
      <span className="handCount" data-over={over ? over : undefined}>
        {p.hand.length}/<span className="handLimit"><span>{p.handSize}</span></span>
      </span>
    </Readout>
  }
  return <>
    <div className="row">
      <Readout open={controls.editor?.setup} className="money bare" data-label={t('Credits')} icon="credits"
        localizedLabel label={text(p.credits + '₡') + (runCredits ? ' + ' + (english
          ? runCredits + (runCredits === 1 ? ' run credit' : ' run credits')
          : t('Run credits') + ' ' + runCredits) : '')}
        help={runCredits
          ? 'The mint ticket shows credits available during this run, including credits on the run event. Automatic payments spend these before the credit pool. Unused bad publicity credits expire at run end.'
          : 'Spend credits to pay for cards and abilities. Unspent credits carry over. A basic action trades 1 click for 1 credit.'}>
        <span className="creditPool">{p.credits}₡</span>
        {runner && <small className="runSlot" aria-hidden="true">
          {!!runCredits && <span className="runPass"><b>{runCredits}₡</b></span>}
        </small>}
      </Readout>
      {handButton(true)}
      <ClickReadout side={side} controls={controls} />
    </div>
    <div className="zones">
      {handButton(false)}
      <Readout className={openList ? 'bare openList' : 'bare'} icon={deckIcon} data-pile="deck" localizedLabel
        label={(openList ? t('View opponent decklist') + ' · ' : '') + t(deck) + ' · ' + (english ? quantity(p.deck, 'card') + ' left' : t('{0} remaining', { 0: quantity(p.deck, 'card') }))}
        help={openList ? 'Select this counter to see the starting list and known card locations.' : runner
          ? 'The Runner’s deck. Draw from here into the grip. The Runner can keep playing with an empty stack.'
          : 'The Corp’s deck. The Corp draws a card at the start of each turn. If the Corp must draw from an empty R&D, the Runner wins.'}
        open={() => {
          if (controls.editor) return controls.editor.zone(runner ? 'stack' : 'rd')
          if (!p.deckOrder) return open(runner ? 'stack' : 'rd')
          inspect(drawOrder(deck, p.deckOrder))
        }}>
        <Icon name={deckIcon} />{p.deck}{openList && <Icon name="log" />}
      </Readout>
      <Readout className={'bare' + (available ? ' pileReady' : '')} icon={discardIcon} data-discard={side}
        localizedLabel label={t(discard) + ' · ' + quantity(p.discard.length, 'card') +
          (available ? ' · ' + (english ? available + ' available' : t('Available') + ' ' + available) : '')}
        help={runner
          ? 'The Runner’s discard pile. Both players can see these cards. Some abilities let the Runner use cards from here again.'
          : 'The Corp’s discard pile. Some cards go here facedown. When the Runner breaches Archives, they turn faceup and the Runner can steal agendas here.'}
        {...here(!zone && guidedPile === side && (runner || menu.targets.has('archives')))}
        open={() => controls.editor ? controls.editor.zone(runner ? 'heap' : 'archives') : inspect({ title: discard, discard: side, faces: p.discard })}>
        <Icon name={discardIcon} />
        {!!available && <span className="readyPileName">{t(discard)}</span>}{p.discard.length}
      </Readout>
    </div>
  </>
}
