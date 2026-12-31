import { display } from '../i18n/slots.ts'
import { catalogKey } from '../i18n/messages.ts'
import { useUnavailable, UnavailableButton } from '../cards/Unavailable.tsx'
import { DisabledButton } from '../DisabledButton.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { memo, useCallback, useState } from 'react'
import { useShallowStable } from './useTableEvents.ts'
import { puzzleTurn } from '../../puzzles/types.ts'
import { alwaysReviewPrograms } from '../../engine/timing.ts'
import type { DamageHit, Player, Side } from '../../types.ts'
import { rival } from '../../protocol.ts'
import { identityName, richText, two } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { suppressionNote } from '../cards/cardStats.ts'
import { abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { FullGame, Tracker } from '../campaign/mission.tsx'
import { HeistTracker } from '../heist.tsx'
import { useFaceArt } from './presentation.ts'
import { identityMove } from './commandLabels.ts'
import { identityButtonActions, identityOffers } from './board.ts'
import { ExtraPiles, SeatResources, useSeatPiles } from './SeatResources.tsx'
import { SeatStats } from './SeatStats.tsx'
import { ScoreArea, useScoreSpace } from './ScoreArea.tsx'
import { OpenHand } from './OpenHand.tsx'
import type { BoardControls, TableProps } from './useTableControls.ts'
import type { SeatMatch } from './playerSeat.ts'
import { IdentityMasthead } from './IdentityMasthead.tsx'
import { identityReminder } from './identityReminders.ts'

type Props = {
  controls: BoardControls
  match: SeatMatch & Pick<TableProps, 'puzzle'>
  covered: boolean
  hitRevision?: number
  hitType?: DamageHit['type']
}

// Portrait taps always inspect. A separate, stable button can spend the
// ability, even when that would also spend the player's last click or credit.
function IdentityAbility({ controls, player }: { controls: BoardControls; player: Player }) {
  const { t, title, text, translate, label: actionLabel } = useLanguage()
  const faceArt = useFaceArt()
  const { v, actions, chosen, breaks, disabled, quick, control, pressed, select } = controls
  const { identity, identityAbility: ability } = player
  const unavailable = useUnavailable(identity)
  if (!ability) return null
  // Never fold a target selection, priority pass, or simultaneous trigger
  // into this control. Check the unfiltered menu too, even in a guided game.
  const offers = identityOffers(player, controls.responses ?? v.actions)
  const eligible = identityButtonActions(player, actions)
  const available = !!eligible.length && !disabled && !breaks.picked.length &&
    (!chosen || chosen.uid === identity.uid)
  const direct = quick && offers.length === 1 && available ? eligible[0] : undefined
  const review = available && !direct
  const message = ability.used ? 'Used this turn' : review ? 'Review ability' : ability.caption
  const caption = <>
    <span>{richText(t(catalogKey(message)))}</span>
    {ability.used ? <Glyph name="check" /> : review ? <Glyph name="launch" /> :
      (ability.clickCost > 0 || !!ability.creditCost) && (
        <span className="identityCost">
          {ability.clickCost > 0 && <>{ability.clickCost > 1 && ability.clickCost}<Glyph name="click" /></>}
          {!!ability.creditCost && <span>{ability.creditCost}₡</span>}
        </span>
      )}
  </>
  const blocked = available ? undefined : unavailable[0]
  const hint = !blocked && identity.suppressed ? t(catalogKey(suppressionNote(identity.suppressed))) : ability.used ? t(catalogKey(message)) : review ? t('Review identity abilities') :
    identityMove(ability, direct ?? blocked, translate) + (available || blocked ? '' : ' ' + t('· Unavailable now'))
  const tooltip = text(hint)
  const label = identityName(title(identity)) + ' · ' + tooltip
  if (blocked)
    return <UnavailableButton action={blocked} label={label} className="identityAbility">{() => caption}</UnavailableButton>
  // Outside its timing window a printed ability has no command or price
  // quote. Keep the same slot and explain which decision prevents its use.
  if (!available && !disabled) {
    const reason = identity.suppressed ? t(catalogKey(suppressionNote(identity.suppressed)))
      : ability.used ? t('You can’t use this ability again this turn.')
      : controls.guide?.hint ? display(text(translate(controls.guide.hint)))
      : controls.guide && controls.taught ? display(t('Choose') + ' · ' + text(actionLabel(controls.taught)))
      : eligible.length && breaks.picked.length ? t('Clear the selected subroutines to use this ability.')
      : eligible.length && chosen ? t('Deselect another card first')
      : t(ability.clickCost ? 'Wait until you can take an action on your turn.'
        : 'You need priority in a paid ability window.')
    return <DisabledButton label={label} className="identityAbility" reason={reason}>{caption}</DisabledButton>
  }
  return (
    <button className="identityAbility" data-used={ability.used || undefined}
      {...control(direct)}
      disabled={disabled}
      data-preview={faceArt(identity)}
      data-limit-note={abilityLimitNote(identity, t)}
      data-action-note={ability.used && identity.turnLimits ? undefined : tooltip}
      aria-label={label}
      title={tooltip}
      onClick={e => {
        if (e.detail > 1) return
        if (direct && !e.shiftKey && !e.ctrlKey) pressed(direct.key)
        else select(identity)
      }}
    >
      {caption}
    </button>
  )
}

const Masthead = memo(IdentityMasthead)
const Resources = memo(SeatResources)
const Stats = memo(SeatStats)
const Piles = memo(ExtraPiles)

export function Players({ controls, match, covered, hitRevision, hitType }: Props) {
  const { t, translate } = useLanguage()
  const { v, select, open } = controls
  const { snap: { brief: b }, chapter } = match
  const puzzle = match.puzzle?.position
  const intro = !match.review && match.snap.lessonBoard
  const scores = useScoreSpace(controls)
  const [expanded, expand] = useState(false)
  const toggle = useCallback(() => expand(show => !show), [])
  const resources = useShallowStable({ v, open, inspect: controls.inspect, editor: controls.editor, lockdown: controls.lockdown, current: controls.current })
  const piles = useSeatPiles(resources, scores.piles)
  const memory = useShallowStable({ open, armed: v.reviewPrograms, always: alwaysReviewPrograms(v) })
  const side = v.side
  const them = rival(side)
  function pilot(s: Side) {
    const p = v[s],
      runner = s === 'runner',
      player = !match.snap.spectator && s === b.side
    const active = v.active === s && v.phase !== 'mulligan' && !v.winner
    const ownLiveSeat = player && !controls.editor && !match.review && !v.winner
    const showAbility = ownLiveSeat && !!p.identityAbility
    // A flip can replace a manual action with a trigger. Keep the score and
    // other controls still, without leaving a disabled action on the new face.
    const passiveRow = ownLiveSeat && !showAbility && identityReminder(p.identity)?.passiveRow
    const ready = !p.identity.suppressed && !showAbility && controls.actions.some(a => a.card === p.identity.uid && !a.secondary)
    return (
      <section className={'pilot ' + s + (active ? ' active' : '')}>
        {runner && hitRevision !== undefined && <i className="hitPulse" data-damage={hitType} key={hitRevision} aria-hidden="true" />}
        {intro ? <div className="introSeat">{t(s === 'corp' ? 'Corp' : 'Runner')} · {player ? t('You') : t('Opponent')}</div> : <div className="seatHead">
          <Masthead side={s} timeline={controls.timeline} identity={p.identity} match={match} prepared={controls.preparedCard === p.identity.uid}
            choice={controls.links.groups.get(p.identity.uid)?.note} hasActionRow={showAbility || !!passiveRow}
            active={active} ready={ready} expanded={expanded} toggle={toggle} select={select} />
          {showAbility && <IdentityAbility controls={controls} player={p} />}
          {passiveRow && <div className="identityAbilityStatus">{translate(passiveRow)}</div>}
        </div>}
        <ScoreArea controls={controls} side={s} scores={scores} open={piles.score} />
        <Resources side={s} piles={piles} setup={controls.editor?.setup} available={controls.menu.piles[s].size}
          clicks={p.clicks} credits={p.credits} runCredits={runner ? v.run?.credits ?? 0 : 0}
          handCount={p.hand.length} handSize={p.handSize} deckCount={p.deck} discardCount={p.discard.length}
          guided={controls.guidedPile === s && (runner || controls.menu.targets.has('archives'))}
          openList={s === them && !match.review && !!match.snap.opponentDecklist} />
        {!intro && <div className="seatInfo">
          <Stats side={s} memory={p.memory} maxMemory={p.maxMemory} tags={p.tags} badPub={p.badPub}
            editTags={controls.editor?.setup} memoryControls={runner && ownLiveSeat && controls.memoryControls ? memory : undefined} />
          <Piles side={s} controls={resources} />
        </div>}
      </section>
    )
  }
  return (
    <aside className="players" inert={covered} ref={scores.rail} data-expanded={expanded || undefined}>
      {pilot(them)}
      {b.puzzle ? (
        puzzle && puzzleTurn(v, puzzle.side) === 0 ? <div className="clock">
          <small>{t('Turn')}</small><strong>{t(v.active === 'corp' ? 'Corp' : 'Runner')}</strong>
        </div> : puzzle?.turns && puzzle.turns > 1 ? <div className="clock">
          <small>{t('Turn')}</small><strong>{puzzleTurn(v, puzzle.side)} / {puzzle.turns}</strong>
        </div> : <div className="clock"><small>{t('Puzzle')}</small>{puzzle && <strong>{t('One turn')}</strong>}</div>
      ) : !intro && ((match.snap.openHands && !match.review) || match.snap.perspective === 'omni') ? (
        <OpenHand controls={controls} />
      ) : v.mission ? (
        <Tracker mission={v.mission} campaign={!!chapter} lesson={b.runId === 'lessons'} turn={v.turn} details={() => open('mission')} />
      ) : b.heist && v.heist ? (
        <HeistTracker heist={b.heist} view={v} details={() => open('mission')} />
      ) : b.fullGame && chapter ? (
        <FullGame chapter={chapter} turn={v.turn} details={() => open('mission')} />
      ) : (
        <div className="clock">
          <small>{t('Turn')}</small>
          <strong>{two(v.turn)}</strong>
        </div>
      )}
      {pilot(side)}
    </aside>
  )
}
