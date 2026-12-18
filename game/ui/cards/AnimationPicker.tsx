import { useId, useLayoutEffect, useRef, useState } from 'react'
import { animationGoals, type AnimationAchievement } from '../../achievements.ts'
import { animatedCards, cardAnimations, type AnimatedCard, type CardAnimation, type CardAnimations } from '../../cardAnimations.ts'
import { cards } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import type { PlayerProfile } from '../account/player.tsx'
import { duration } from '../animationSpeed.ts'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { useMotionPreferences } from '../motionPreferences.tsx'
import { Modal } from '../shared.tsx'
import { accentPlay } from '../table/playAccent.ts'
import { cardFlight, cardReveal } from '../table/cardFlight.ts'
import { useCardArt } from './artwork.ts'
import './animationPicker.css'

export function animationSummary(choices: CardAnimations) {
  return animatedCards.some(id => choices[id]) ? 'Custom' : 'Standard reveal'
}

function Preview({ id, name }: { id: AnimatedCard; name?: string }) {
  const { t } = useLanguage()
  const { reduce } = useMotionPreferences()
  const art = useCardArt()
  const face = useRef<HTMLDivElement>(null)
  const [take, play] = useState(0)
  useLayoutEffect(() => {
    const card = face.current!
    const flight = cardFlight('animationPreview')
    const { peak, peakScale, settle, release, face: reveal } = cardReveal
    const animate = take > 0 && !reduce
    if (animate) {
      flight.fx(card, [
        { transform: 'translateY(38%) scale(.64)', opacity: 0, easing: 'ease' },
        { transform: 'scale(' + peakScale + ')', opacity: 1, offset: peak / settle, easing: 'ease' },
        { transform: 'none' },
      ], settle)
    }
    // The stage always reserves two face widths, including before showModal.
    accentPlay(id, name, card, flight, 1, 2)
    if (!animate) for (const move of flight.moves) {
      move.pause()
      move.currentTime = duration(reveal + (release - reveal) * .6)
    }
    return () => {
      for (const move of flight.moves) move.cancel()
      card.querySelectorAll('.playAccent').forEach(el => el.remove())
    }
  }, [id, name, take, reduce])
  return <div className="animationPreview">
    <div className="animationStage" aria-hidden="true">
      <div ref={face} className="playFace"><img src={art(cards[id].art)} alt="" /></div>
    </div>
    <button disabled={reduce} onClick={() => play(n => n + 1)}><Glyph name="play" />{t('Preview')}</button>
    {reduce && <p>{t('Reduced motion is on. Previews show a still image.')}</p>}
  </div>
}

export function AnimationPicker({ current, select, rewards, initial, side = 'runner' }: {
  rewards: string[]; initial?: AnimationAchievement
  current: CardAnimations; select: (edits: CardAnimations) => void; side?: Side
}) {
  const { t, card } = useLanguage()
  const art = useCardArt()
  const group = useId()
  const [id, pick] = useState(() => initial?.card ?? animatedCards.find(k => cards[k].side === side) ?? animatedCards[0])
  const [inspect, inspectLocked] = useState<CardAnimation | undefined>(initial?.design)
  const locked = (option: CardAnimation) => !rewards.includes(animationGoals[option].id)
  const preview = inspect && locked(inspect) ? inspect : undefined
  const name = preview ?? current[id]
  return <div className="animationPanel">
    <section className={'animationPicker ' + cards[id].side} aria-label={t('Card animations')}>
      <div className="animationCards" role="group" aria-label={t('Card')}>
        {animatedCards.map(k => <button key={k} className={cards[k].side} aria-pressed={id === k}
          aria-label={card(cards[k]).title} aria-describedby={group + k} onClick={() => { pick(k); inspectLocked(undefined) }}>
          <img src={art(cards[k].art)} alt="" />
          <span>{card(cards[k]).title}<small id={group + k}>{t(current[k] ?? 'Standard reveal')}</small></span>
        </button>)}
      </div>
      <fieldset className="animationOptions" aria-label={card(cards[id]).title}>
        {[undefined, ...cardAnimations[id]].map(option => option && locked(option)
          ? <button key={option} aria-pressed={option === preview} aria-description={t('Locked') + ' · ' + t('Preview only')}
              onClick={() => inspectLocked(option)}><Glyph name="lock" />{t(option)}</button>
          : <label key={option ?? 'standard'}>
              <input type="radio" name={group} checked={option === current[id]}
                onClick={() => inspectLocked(undefined)}
                onChange={() => { inspectLocked(undefined); select({ [id]: option }) }} />
              {t(option ?? 'Standard reveal')}
            </label>)}
      </fieldset>
      {preview && <div className="animationGoal" role="status">
        <strong><Glyph name="lock" /> {t(animationGoals[preview].title)} · {t('Preview only')}</strong>
        <p>{t(animationGoals[preview].description, { card: card(cards[id]).title })}</p>
      </div>}
      <Preview key={id + name} id={id} name={name} />
      <div className="animationNote">
        <p>{preview ? t('Earn these in Skirmish or multiplayer. Unlocks last across games.') : t('Players and spectators see these animations when you play these cards. Each match keeps the choices you start with.')}</p>
        <button className="bare" disabled={!animatedCards.some(k => current[k])}
          onClick={() => { inspectLocked(undefined); select(Object.fromEntries(animatedCards.map(k => [k, undefined]))) }}>{t('Reset')}</button>
      </div>
    </section>
  </div>
}

type Props = { profile: PlayerProfile; side?: Side; status?: string }

export function AnimationDialog({ profile, side, status, initial, close }: Props & {
  initial?: AnimationAchievement; close: () => void
}) {
  const { t } = useLanguage()
  const [edits, edit] = useState<CardAnimations>(() =>
    initial && profile.rewards.includes(initial.id) ? { [initial.card]: initial.design } : {})
  const saved = profile.cardAnimations
  const current = { ...saved, ...edits }
  return <Modal label={t('Card animations')} close={close}>
    <h2>{t('Card animations')}</h2>
    <AnimationPicker side={side} current={current} rewards={profile.rewards} initial={initial}
      select={change => edit(prev => ({ ...prev, ...change }))} />
    <div className="animationActions">
      {status && <small role="status">{status}</small>}
      <button className="bare" onClick={close}>{t('Cancel')}</button>
      <button className="primary" disabled={animatedCards.every(k => saved[k] === current[k])}
        onClick={() => { profile.setAppearance({ cardAnimations: edits }); close() }}>{t('Save')}</button>
    </div>
  </Modal>
}

export function AnimationSettings(props: Props) {
  const { t } = useLanguage()
  const [open, show] = useState(false)
  const { profile, side } = props
  return <>
    <button className={side ? 'animationSettings bare' : 'animationSettings'} aria-haspopup="dialog" aria-label={t('Card animations')}
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      <Glyph name="play" />{t('Card animations')}
      {!side && <span className="backName">{t(animationSummary(profile.cardAnimations))}</span>}
      {!side && <Glyph name="chevron" />}
    </button>
    {open && <AnimationDialog {...props} close={() => show(false)} />}
  </>
}
