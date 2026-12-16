import { useLanguage } from '../i18n/language.tsx'
import type { Side } from '../../types.ts'
import { ClickPips, Glyph, Icon } from '../icons.tsx'
import { clickHelp } from './lessonTerms.ts'
import { centrals, discardName, drawOrder, here } from './presentation.ts'
import { discardPile, extraPile, extraPiles } from './piles.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'
import './handLimit.css'

export function DiscardShortcuts({ sides, controls }: { sides: Side[]; controls: BoardControls }) {
  const { t, title } = useLanguage()
  return <div className="windowTools" aria-live="polite">
    {sides.map(side => {
      const eligible = controls.menu.piles[side]
      const detail = eligible.size === 1
        ? '· ' + title(eligible.values().next().value!)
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
  const { t, quantity } = useLanguage()
  const cards = controls.v[side].other.filter(face => face !== controls.lockdown?.face)
  if (!cards.length) return null
  return <div className="extraPiles">
    {Object.entries(extraPiles).map(([key, { title, short, icon, help }]) => {
      const faces = cards.filter(f => extraPile(f) === key)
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

export function ClickReadout({ side, controls, dock }: { side: Side; controls: Pick<ResourceControls, 'v' | 'editor'>; dock?: boolean }) {
  const { t, locale } = useLanguage()
  const p = controls.v[side]
  const clicks = side === 'runner' ? 4 : 3
  return <Readout open={controls.editor?.setup} className={dock ? 'clickCount bare' : 'clicks bare'} data-click-side={side} data-label={t('Clicks')} icon="click" localizedLabel
    label={locale === 'en' ? p.clicks + (p.clicks === 1 ? ' click remaining' : ' clicks remaining')
      : t('{n} clicks left this turn', { n: p.clicks })}
    help={clickHelp}>
    <ClickPips remaining={p.clicks} total={clicks} />
  </Readout>
}

export function SeatResources({ side, controls, openList, available, guided }: {
  side: Side; controls: ResourceControls; openList: boolean; available: number; guided: boolean
}) {
  const { t, quantity, locale, text } = useLanguage()
  const english = locale === 'en'
  const { v, inspect, open } = controls
  const p = v[side]
  const runner = side === 'runner'
  const runCredits = runner ? v.run?.credits ?? 0 : 0
  const hand = runner ? 'Grip' : 'HQ'
  const deck = runner ? 'Stack' : 'R&D'
  const discard = discardName(side)
  const handIcon = runner ? 'hand' : centrals.hq.icon
  const deckIcon = runner ? 'deck' : centrals.rd.icon
  const discardIcon = centrals.archives.icon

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
          ? 'Automatic payments use run credits, including those on the run event, before your credit pool. Bad publicity credits expire when the run ends.'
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
          ? 'The Runner can keep playing even if their deck is empty.'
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
        {...here(guided)}
        open={() => controls.editor ? controls.editor.zone(runner ? 'heap' : 'archives') : inspect(discardPile(v, side))}>
        <Icon name={discardIcon} />
        {!!available && <span className="readyPileName">{t(discard)}</span>}{p.discard.length}
      </Readout>
    </div>
  </>
}
