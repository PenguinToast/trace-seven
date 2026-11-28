import type { Side } from '../../types.ts'
import { ClickPips, Icon } from '../icons.tsx'
import { centrals, discardName, here } from './presentation.ts'
import { extraPile, extraPiles } from './piles.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'

const count = (n: number, unit: string) => n + ' ' + unit + (n === 1 ? '' : 's')

export function ExtraPiles({ side, controls }: { side: Side; controls: BoardControls }) {
  const cards = controls.v[side].other
  if (!cards.length) return null
  return <div className="extraPiles">
    {Object.entries(extraPiles).map(([key, { title, short, icon, help }]) => {
      const faces = cards.filter(f => extraPile(f) === key)
      if (!faces.length) return null
      return <Readout key={key} className="bare" data-pile={key} icon={icon} help={help}
        label={title + ' · ' + count(faces.length, 'card')}
        open={() => controls.inspect({ title, faces })}>
        <Icon name={icon} /><span>{short}</span>{faces.length}
      </Readout>
    })}
  </div>
}

export function SeatResources({ side, controls }: { side: Side; controls: BoardControls }) {
  const { v, menu, zone, guidedPile, inspect, open } = controls
  const p = v[side]
  const runner = side === 'runner'
  const runCredits = runner ? v.run?.credits ?? 0 : 0
  const clicks = runner ? 4 : 3
  const hand = runner ? 'Grip' : 'HQ'
  const deck = runner ? 'Stack' : 'R&D'
  const discard = discardName(side)
  const handIcon = runner ? 'hand' : centrals.hq.icon
  const deckIcon = runner ? 'deck' : centrals.rd.icon
  const discardIcon = runner ? 'archive' : centrals.archives.icon
  const available = menu.piles[side].size

  function handButton(compact: boolean) {
    return <Readout className={compact ? 'seatHand bare' : 'bare'} data-pile={compact ? undefined : 'hand'}
      label={hand + ' · ' + count(p.hand.length, 'card') + ' · Limit ' + p.handSize}
      help={runner
        ? 'The Runner’s hand. Discard down to the limit at turn’s end. Taking more damage than cards in the grip causes a flatline.'
        : 'The Corp’s hand. Discard down to the limit at turn’s end. A breach of HQ normally gives the Runner access to one random card from this hand.'}
      icon={handIcon} open={() => inspect({ title: hand, faces: p.hand })}>
      <Icon name={handIcon} />{p.hand.length}/{p.handSize}
    </Readout>
  }
  return <>
    <div className="row">
      <Readout className="money bare" icon="credits"
        label={count(p.credits, 'credit') + (runCredits ? ' + ' + count(runCredits, 'run credit') : '')}
        help={runCredits
          ? 'The extra credits are spent first by default. Any left over expire when the run ends. The rest stay in the Runner’s credit pool.'
          : 'Spend credits to pay for cards and abilities. Unspent credits carry over. A basic action trades 1 click for 1 credit.'}>
        {p.credits}₡
        {!!runCredits && <small>+{runCredits}₡</small>}
      </Readout>
      {handButton(true)}
      <Readout className="clicks bare" icon="diamond" label={count(p.clicks, 'click') + ' remaining'}
        help={'Each filled diamond is a click to spend on an action. The ' + (runner ? 'Runner' : 'Corp') +
          ' normally gets ' + clicks + ' fresh clicks each turn. Unspent clicks expire.'}>
        <ClickPips remaining={p.clicks} total={clicks} />
      </Readout>
    </div>
    <div className="zones">
      {handButton(false)}
      <Readout className="bare" icon={deckIcon} data-pile="deck" label={deck + ' · ' + count(p.deck, 'card') + ' left'}
        help={runner
          ? 'The Runner’s deck. Draw from here into the grip. The Runner can keep playing with an empty stack.'
          : 'The Corp’s deck. The Corp draws a card at the start of each turn. If the Corp must draw from an empty R&D, the Runner wins.'}
        open={() => {
          if (!p.deckOrder) return open(runner ? 'stack' : 'rd')
          inspect({ title: deck + ' · draw order', faces: p.deckOrder.map((id, i) => ({ id, uid: String(i) })) })
        }}>
        <Icon name={deckIcon} />{p.deck}
      </Readout>
      <Readout className={'bare' + (available ? ' pileReady' : '')} icon={discardIcon} data-discard={side}
        label={discard + ' · ' + count(p.discard.length, 'card') + (available ? ' · ' + available + ' available' : '')}
        help={runner
          ? 'The Runner’s discard pile. Both players can see these cards. Some abilities let the Runner use cards from here again.'
          : 'The Corp’s discard pile. Some cards go here facedown. When the Runner breaches Archives, they turn faceup and the Runner can steal agendas here.'}
        {...here(!zone && guidedPile === side && (runner || menu.targets.has('archives')))}
        open={() => inspect({ title: discard, discard: side, faces: p.discard })}>
        {(!runner || !available) && <Icon name={discardIcon} />}
        {!!available && <span className="readyPileName">{discard}</span>}{p.discard.length}
      </Readout>
    </div>
  </>
}
