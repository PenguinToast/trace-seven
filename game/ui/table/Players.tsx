import type { Side } from '../../types.ts'
import { difficulty, rival } from '../../protocol.ts'
import { cast } from '../../story/index.ts'
import { cardStats } from '../cards/cardStats.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { Icon, title, two } from '../shared.tsx'
import { FullGame, Tracker } from '../campaign/mission.tsx'
import { discardName, faceArt, here } from './presentation.ts'
import type { BoardControls, TableProps } from './useTableControls.ts'

type Props = {
  controls: Pick<BoardControls, 'v' | 'menu' | 'zone' | 'guidedPile' | 'select' | 'inspect' | 'open'>
  match: Pick<TableProps, 'snap' | 'chapter' | 'opponent'>
  covered: boolean
}

export function Players({ controls, match, covered }: Props) {
  const { v, menu, zone, guidedPile, select, inspect, open } = controls
  const { snap: { brief: b }, chapter, opponent } = match
  const side = v.side
  const them = rival(side)
  function pilot(s: Side) {
    const p = v[s],
      runner = s === 'runner',
      player = s === b.side
    const discard = discardName(s)
    const available = menu.piles[s].size
    const stats = cardStats(p.identity, { hosted: true })
    const pilotName = chapter
      ? player
        ? cast[runner ? 'Iara' : 'Celia'].name
        : chapter.opponent
      : title(p.identity).split(':')[0]
    return (
      <section className={'pilot ' + s + ' ' + (v.active === s ? 'active' : '')}>
        <button
          className="bare ident"
          data-preview={faceArt(p.identity)}
          data-uid={p.identity.uid}
          onClick={() => select(p.identity)}
          aria-description={stats.map(s => s.description).join('. ') || undefined}
          title={title(p.identity)}
        >
          <span
            className={'avatar ' + s}
            data-voice={player ? undefined : chapter?.opponentPortrait}
            style={
              !chapter || (!player && !chapter.opponentPortrait)
                ? {
                    backgroundImage: 'url(' + faceArt(p.identity) + ')',
                    backgroundSize: '140%',
                    backgroundPosition: '50% 25%',
                  }
                : undefined
            }
          />
          <div>
            <small>
              {s} · {player ? 'You' : opponent || difficulty[b.level || 0]}
            </small>
            <h3>{pilotName}</h3>
            <CardTokens stats={stats} />
          </div>
        </button>
        <button className="track bare" onClick={() => inspect({ title: 'Scored agendas', faces: p.scored })}>
          <span>
            {Array.from({ length: p.goal }, (_, i) => (
              <i className={i < p.points ? 'point' : ''} key={i} />
            ))}
          </span>
          {p.points} / {p.goal} AP
        </button>
        <div className="row">
          <strong className="money" title="Credits" key={p.credits}>
            <Icon name="credits" />
            {p.credits}
            {runner && !!v.run?.credits && <small> +{v.run.credits}</small>}
          </strong>
          <div className="clicks" aria-label={p.clicks + ' clicks'} title="Clicks remaining">
            {'◆'.repeat(Math.max(0, p.clicks))}
            {'◇'.repeat(Math.max(0, (runner ? 4 : 3) - p.clicks))}
          </div>
        </div>
        <div className="zones">
          <button
            className="bare"
            title="Hand"
            onClick={() => inspect({ title: runner ? 'Grip' : 'HQ', faces: p.hand })}
          >
            <Icon name="hand" />
            {p.hand.length}/{p.handSize}
          </button>
          <button
            className="bare"
            title="Deck"
            onClick={() =>
              inspect({
                title: (runner ? 'Stack' : 'R&D') + ' · ' + p.deck + ' cards',
                faces: p.deckOrder?.map((id, i) => ({ id, uid: String(i) })) || [],
              })
            }
          >
            <Icon name="deck" />
            {p.deck}
          </button>
          <button
            className={'bare' + (available ? ' pileReady' : '')}
            title={discard}
            data-discard={s}
            aria-haspopup="dialog"
            aria-label={
              discard + ', ' + p.discard.length + ' cards' + (available ? ', ' + available + ' available' : '')
            }
            {...here(!zone && guidedPile === s && (runner || menu.targets.has('archives')))}
            onClick={() => inspect({ title: discard, discard: s, faces: p.discard })}
          >
            {available ? discard + ' ' : <Icon name="archive" />}
            {p.discard.length}
          </button>
        </div>
        <small>
          {runner ? p.memory + '/' + p.maxMemory + ' MU · ' + p.tags + ' tags' : p.badPub + ' bad publicity'}
          {p.other.length > 0 && (
            <button className="bare" onClick={() => inspect({ title: 'Other cards', faces: p.other })}>
              Other {p.other.length}
            </button>
          )}
        </small>
      </section>
    )
  }
  return (
    <aside className="players" inert={covered}>
      {pilot(them)}
      {v.mission ? (
        <Tracker mission={v.mission} turn={v.turn} details={() => open('mission')} />
      ) : b.fullGame && chapter ? (
        <FullGame chapter={chapter} turn={v.turn} details={() => open('mission')} />
      ) : (
        <div className="clock">
          <small>Turn</small>
          <strong>{two(v.turn)}</strong>
        </div>
      )}
      {pilot(side)}
    </aside>
  )
}
