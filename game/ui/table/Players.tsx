import { useState } from 'react'
import type { Side } from '../../types.ts'
import { difficulty, rival } from '../../protocol.ts'
import { cast } from '../../story/index.ts'
import { cardStats } from '../cards/cardStats.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { identityName, title, two } from '../shared.tsx'
import { adaptiveSkill, playerName } from '../playerName.ts'
import { FullGame, Tracker } from '../campaign/mission.tsx'
import { HeistTracker } from '../heist.tsx'
import { faceArt } from './presentation.ts'
import { SeatChanges, type Feedback } from './ChangeFeedback.tsx'
import { ExtraPiles, SeatResources } from './SeatResources.tsx'
import { SeatStats } from './SeatStats.tsx'
import { ScoreArea, useScoreSpace } from './ScoreArea.tsx'
import { OpenHand } from './OpenHand.tsx'
import type { BoardControls, TableProps } from './useTableControls.ts'

type Props = {
  controls: BoardControls
  match: Pick<TableProps, 'snap' | 'chapter' | 'opponentOnline' | 'waiting' | 'review'>
  covered: boolean
  hitRevision?: number
  changes: Feedback
}

export function Players({ controls, match, covered, changes, hitRevision }: Props) {
  const { v, select, open } = controls
  const { snap: { brief: b }, chapter, opponentOnline, waiting } = match
  const intro = !match.review && match.snap.lessonBoard
  const scores = useScoreSpace(controls)
  const [expanded, expand] = useState(false)
  const side = v.side
  const them = rival(side)
  function pilot(s: Side) {
    const p = v[s],
      runner = s === 'runner',
      player = !match.snap.spectator && s === b.side
    const stats = cardStats(p.identity, { hosted: true })
    const active = v.active === s && v.phase !== 'mulligan' && !v.winner
    const ready = controls.actions.some(a => a.card === p.identity.uid && !a.secondary)
    const printed = title(p.identity)
    const name = identityName(printed)
    const tier = !player && !match.review ? match.snap.botTier : undefined
    const aiName = tier === undefined ? chapter?.opponent || difficulty[b.level || 0]
      : chapter ? adaptiveSkill(tier) + ' · ' + chapter.opponent : 'Auto · ' + adaptiveSkill(tier)
    const pilotName = match.snap.spectator?.[s] ?? (player
      ? chapter ? 'You · ' + cast[runner ? 'Iara' : 'Celia'].name : 'You'
      : b.opponent ? playerName(b.opponent) : b.room || match.snap.openHands ? 'Opponent' : aiName)
    const presence = !player && !b.winner && !waiting && opponentOnline !== undefined
      ? opponentOnline ? 'Online' : 'Offline'
      : undefined
    const identification = [s, pilotName, presence, printed].filter(Boolean).join(' · ')
    const details = (expanded ? 'Hide' : 'Show') + ' player details and piles'
    return (
      <section className={'pilot ' + s + (active ? ' active' : '')}>
        {runner && hitRevision !== undefined && <i className="hitPulse" key={hitRevision} aria-hidden="true" />}
        {intro ? <div className="introSeat">{s} · {player ? 'You' : 'Opponent'}</div> : <div className="seatHead">
          <button
            className="bare ident"
            aria-current={active || undefined}
            data-ready={ready || undefined}
            data-action-note={ready ? 'Review identity abilities' : undefined}
            data-preview={faceArt(p.identity)}
            data-uid={p.identity.uid}
            onClick={() => select(p.identity)}
            aria-description={stats.map(s => s.description).join('. ') || undefined}
            title={b.room || match.snap.spectator || tier !== undefined ? identification : printed}
            aria-label={identification + (ready ? ' · Review identity abilities' : '')}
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
                {s}{presence ? <i className="seatPresence" data-status={presence} /> : pilotName && ' · '}
                {presence === 'Offline' && 'Offline · '}<bdi>{pilotName}</bdi>
              </small>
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
        </div>}
        <ScoreArea controls={controls} side={s} scores={scores} />
        <SeatResources side={s} controls={controls} />
        {!intro && <div className="seatInfo">
          <SeatStats player={p} side={s} />
          <ExtraPiles side={s} controls={controls} />
          <SeatChanges side={s} self={player} changes={changes} open={() => open('changes')} />
        </div>}
      </section>
    )
  }
  return (
    <aside className="players" inert={covered} ref={scores.rail} data-expanded={expanded || undefined}
      data-adaptive={match.snap.botTier !== undefined || undefined}>
      {pilot(them)}
      {intro ? null : b.puzzle ? (
        <div className="clock"><small>Puzzle</small><strong>One turn</strong></div>
      ) : (match.snap.openHands && !match.review) || match.snap.perspective === 'omni' ? (
        <OpenHand controls={controls} />
      ) : v.mission ? (
        <Tracker mission={v.mission} campaign={!!chapter} lesson={b.runId === 'lessons'} turn={v.turn} details={() => open('mission')} />
      ) : b.heist && v.heist ? (
        <HeistTracker heist={b.heist} view={v} details={() => open('mission')} />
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
