import { useState } from 'react'
import type { Side } from '../../types.ts'
import { difficulty, rival } from '../../protocol.ts'
import { cast } from '../../story/index.ts'
import { cardStats } from '../cards/cardStats.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { Icon, identityName, title, two } from '../shared.tsx'
import { FullGame, Tracker } from '../campaign/mission.tsx'
import { discardName, faceArt, here } from './presentation.ts'
import { SeatChanges, type Feedback } from './ChangeFeedback.tsx'
import { SeatStats } from './SeatStats.tsx'
import { ScoreArea, useScoreSpace } from './ScoreArea.tsx'
import type { BoardControls, TableProps } from './useTableControls.ts'

type Props = {
  controls: BoardControls
  match: Pick<TableProps, 'snap' | 'chapter' | 'opponent'>
  covered: boolean
  hitRevision?: number
  changes: Feedback
}

export function Players({ controls, match, covered, changes, hitRevision }: Props) {
  const { v, menu, zone, guidedPile, select, inspect, open } = controls
  const { snap: { brief: b }, chapter, opponent } = match
  const scores = useScoreSpace(controls)
  const [expanded, expand] = useState(false)
  const side = v.side
  const them = rival(side)
  function pilot(s: Side) {
    const p = v[s],
      runner = s === 'runner',
      player = s === b.side
    const discard = discardName(s)
    const available = menu.piles[s].size
    const stats = cardStats(p.identity, { hosted: true })
    const ready = controls.actions.some(a => a.card === p.identity.uid && !a.secondary)
    const printed = title(p.identity)
    const name = identityName(printed)
    const pilotName = player
      ? chapter ? 'You · ' + cast[runner ? 'Iara' : 'Celia'].name : 'You'
      : chapter?.opponent || opponent || difficulty[b.level || 0]
    const details = (expanded ? 'Hide' : 'Show') + ' player details and piles'
    return (
      <section className={'pilot ' + s + ' ' + (v.active === s ? 'active' : '')}>
        {runner && hitRevision !== undefined && <i className="hitPulse" key={hitRevision} aria-hidden="true" />}
        <div className="seatHead">
          <button
            className="bare ident"
            data-ready={ready || undefined}
            data-preview={faceArt(p.identity)}
            data-uid={p.identity.uid}
            onClick={() => select(p.identity)}
            aria-description={stats.map(s => s.description).join('. ') || undefined}
            title={printed}
            aria-label={s + ' · ' + pilotName + ' · ' + printed + (ready ? ' · Play available' : '')}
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
              <small>{s} · {pilotName}</small>
              <h3>{name}</h3>
              <CardTokens stats={stats} />
            </div>
          </button>
          <button className="seatToggle bare" aria-expanded={expanded}
            title={details} aria-label={details + ' · ' + name} onClick={() => expand(!expanded)}>
            <svg aria-hidden="true" viewBox="0 0 16 16" width="16">
              <path d="m3 6 5 5 5-5" fill="none" stroke="currentColor" strokeWidth="1.7" />
            </svg>
          </button>
        </div>
        <ScoreArea controls={controls} side={s} scores={scores} />
        <div className="row">
          <strong className="money" title="Credits" key={p.credits}>
            <Icon name="credits" />
            {p.credits}
            {runner && !!v.run?.credits && <small> +{v.run.credits}</small>}
          </strong>
          <button className="seatHand bare" aria-haspopup="dialog"
            aria-label={(runner ? 'Grip' : 'HQ') + ', ' + p.hand.length + ' of ' + p.handSize + ' cards'}
            onClick={() => inspect({ title: runner ? 'Grip' : 'HQ', faces: p.hand })}>
            <Icon name="hand" />{p.hand.length}/{p.handSize}
          </button>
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
            title={runner ? 'Inspect stack' : 'Inspect R&D'}
            aria-label={(runner ? 'Stack' : 'R&D') + ', ' + p.deck + ' cards left'}
            aria-haspopup="dialog"
            onClick={() => {
              if (!p.deckOrder) return open(runner ? 'stack' : 'rd')
              inspect({
                title: (runner ? 'Stack' : 'R&D') + ' · draw order',
                faces: p.deckOrder.map((id, i) => ({ id, uid: String(i) })),
              })
            }}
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
        {p.other.length > 0 && (
          <button className="seatOther bare" onClick={() => inspect({ title: 'Other cards', faces: p.other })}>
            Other {p.other.length}
          </button>
        )}
        <SeatStats player={p} side={s} />
        <SeatChanges side={s} self={player} changes={changes} open={() => open('changes')} />
      </section>
    )
  }
  return (
    <aside className="players" inert={covered} ref={scores.rail} data-expanded={expanded || undefined}>
      {pilot(them)}
      {b.puzzle ? (
        <div className="clock"><small>Puzzle</small><strong>One turn</strong></div>
      ) : v.mission ? (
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
