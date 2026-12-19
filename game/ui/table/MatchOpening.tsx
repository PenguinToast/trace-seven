import { catalogKey } from '../i18n/messages.ts'
import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCardArt } from '../cards/artwork.ts'
import { useLayoutEffect, useRef, type CSSProperties } from 'react'
import { raid } from '../../heist/model.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Chapter } from '../../story/index.ts'
import type { Side } from '../../types.ts'
import { openingGoals, protagonist } from '../campaign/mission.tsx'
import { portraits, sceneArt, sitePainting } from '../art/sources.ts'
import { goals } from '../heistCards.tsx'
import { missionGoal, missionName } from '../heistContracts.tsx'
import { levels } from '../heistSymbols.ts'
import { identityName } from '../cards/names.ts'
import { boundaryHeading, heistStage, identityArt } from './boundaryArt.ts'
import type { Boundary } from './matchBoundary.ts'
import { startOpeningMotion } from './openingMotion.ts'
import { playerSeat } from './playerSeat.ts'
import './matchOpening.css'

type Props = { snap: Snapshot; chapter?: Chapter; boundary: Boundary }

function usePortrait({ snap, chapter }: Props, side: Side) {
  const { t, title } = useLanguage()
  const cardArt = useCardArt()
  const { role, name, self } = playerSeat({ snap, chapter }, side, t)
  const face = snap.view[side].identity
  const h = snap.brief.heist
  const id = identityName(title(face))
  let art = identityArt(face, cardArt)
  let hero: string = id
  let credit = role + ' · ' + name
  let crop: 'identity' | 'radio' | 'desk' | 'portrait' | 'landscape' = 'identity'
  if (chapter) {
    hero = self ? protagonist(chapter, t) : t(catalogKey(chapter.opponent))
    credit = role + (self ? ' · ' + t('You') : '')
    // Use the same portraits as the seat. Keep a generic opponent's
    // actual identity illustration when the story supplies no character.
    const actor = self ? (side === 'runner' ? 'Iara' : 'Celia') : chapter.opponentPortrait
    if (actor === 'Iara' || actor === 'Celia') {
      crop = actor === 'Iara' ? 'radio' : 'desk'
      art = sceneArt(crop)
    } else if (actor) {
      crop = 'portrait'
      art = portraits[actor]
    } else if (snap.brief.chapter === 1) {
      crop = 'desk'
      art = sceneArt(crop)
    }
  } else if (h && side === 'corp') {
    art = sitePainting('headquarters')
    hero = t('Headquarters')
    credit = id + ' · ' + t('Security') + ' ' + levels[h.security - 1]
    crop = 'landscape'
  }
  return { hero, credit, crop, art }
}

function CutSide({ context, side }: { context: Props; side: Side }) {
  const { art, hero, credit, crop } = usePortrait(context, side)
  return <div className={'cutHalf ' + side}>
    <div className="cutWindow" data-crop={crop}>
      {art && <div className="cutPainting"><img src={art} alt="" fetchPriority="high" /></div>}
    </div>
    <div className="cutSeat">
      <small><bdi>{credit}</bdi></small>
      <strong><bdi>{hero}</bdi></strong>
    </div>
  </div>
}

function goalLine({ snap, chapter }: Props) {
  const { brief: b, view } = snap
  if (b.heist) {
    const site = raid(b.heist)
    return msg(catalogKey(site ? missionGoal(site) : goals[b.heist.job]))
  }
  if (chapter && view.mission && !chapter.fullGame) return msg(catalogKey(openingGoals[view.mission.id]))
  return msg('First to {0} agenda points.', view[b.side].goal)
}

export function MatchOpening(context: Props) {
  const { t, translate } = useLanguage()
  const { snap, chapter, boundary: { style, ms, skip } } = context
  const { brief: b } = snap
  const root = useRef<HTMLDivElement>(null)
  const site = b.heist && raid(b.heist)
  const heading = translate(boundaryHeading(b, chapter))
  const first = t(b.heist && b.heist.job !== 'hq' ? 'Runner goes first' : 'Corp goes first')
  const goal = translate(goalLine(context))
  const cut = style === 'crosscut'
  useLayoutEffect(() => {
    const el = root.current!
    const table = el.closest<HTMLElement>('.table')!
    // The table fits the far hand in its own layout effect. Measure both
    // hands together after that render, before the first frame of the deal.
    let settle: (() => void) | undefined
    const frame = requestAnimationFrame(() => { settle = startOpeningMotion(table, el, snap, style, ms) })
    const stop = () => { cancelAnimationFrame(frame); settle?.() }
    const cancel = (e: Event) => {
      // The splash owns its own taps. An early action on the exposed board
      // still goes through on the same pointer/keyboard event.
      if (e.type === 'pointerdown' && el.contains(e.target as Node)) return
      if (e instanceof KeyboardEvent && e.key === 'Escape') {
        e.preventDefault()
        e.stopPropagation()
      }
      skip()
    }
    const controls = new AbortController()
    for (const event of ['keydown', 'pointerdown'])
      window.addEventListener(event, cancel, { capture: true, signal: controls.signal })
    // CSS reorients the cut as the viewport turns. Settle only the old
    // deal coordinates so no card flies into a slot that has moved.
    window.addEventListener('resize', stop, { once: true, signal: controls.signal })
    return () => { controls.abort(); stop() }
    // A Corp keep / a new log entry can arrive while the Runner is still
    // seeing the cut. The first visible hand and the landing slots are fixed.
  }, [style, ms, skip])

  return <div ref={root} className="matchOpening" data-style={style}
    style={{ '--opening-ms': ms + 'ms' } as CSSProperties}>
    <div className="openingFx" aria-hidden="true" />
    {cut ? <div className="openingCut">
      <CutSide side="runner" context={context} />
      <CutSide side="corp" context={context} />
      <div className="cutSeam" />
      <div className="cutVersus" aria-hidden="true"><span>{t('VS')}</span></div>
      <div className="cutContext"><small>{heading}</small></div>
      <div className="cutGoal">
        <div><small>{t('Goal')}</small><span>{goal}</span></div>
        <span>{first}</span>
      </div>
      <div className="cutShield" aria-hidden="true" onClick={skip} />
    </div> : <div className="openingSignal">
      <small>{translate(heistStage(b.heist!))} {t('· Security')} {levels[b.heist!.security - 1]}</small>
      <strong>{site ? t(missionName(site)) : heading}</strong>
      <span>{goal} {first}.</span>
    </div>}
    <button type="button" className="skipOpening" aria-label={t('Skip opening animation')} onClick={skip}>{t('Skip')}</button>
  </div>
}
