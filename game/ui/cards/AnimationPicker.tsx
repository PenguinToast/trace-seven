import { cardLabel } from './names.ts'
import { visibleLimit } from '../disabled.ts'
import { useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { animationGoals } from '../../achievements.ts'
import { animatedCards, cardAnimations, type AnimatedCard, type CardAnimation, type CardAnimations } from '../../cardAnimations.ts'
import { cards } from '../../catalog.ts'
import type { Side } from '../../types.ts'
import type { PlayerProfile } from '../account/player.tsx'
import { duration } from '../animationSpeed.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { useMotionPreferences } from '../motionPreferences.tsx'
import { SettingsHelp } from '../SettingsHelp.tsx'
import { Modal, dismissMenu } from '../shared.tsx'
import { finaleMs } from '../table/boundaryPolicy.ts'
import { kineticTiming, orbitalTag, orbitalHit, orbitalFatal } from '../table/kineticStrike.ts'
import { diveTiming, undertow, winningDive } from '../table/undertow.ts'
import { accentPlay, drawAccent } from '../table/playAccent.ts'
import { cardFlight, cardReveal } from '../table/cardFlight.ts'
import { showRootPower } from '../table/rootPower.ts'
import { Badge } from './AchievementBadge.tsx'
import { AnimationCards } from './AnimationCards.tsx'
import { useCardArt } from './artwork.ts'
import './animationPicker.css'

export const animationHelp = 'Both players and spectators see this in new matches.'

export function animationSummary(choices: CardAnimations) {
  return animatedCards.some(id => choices[id]) ? 'Custom' : 'Standard reveal'
}

type PreviewProps = { id: AnimatedCard; name?: string }
const outcomes = {
  Undertow: [
    { title: 'On play', design: undertow, ms: diveTiming.play, still: .64 },
    { title: 'Winning steal', design: winningDive, ms: finaleMs('deep_dive') * diveTiming.winSpan, still: .65 },
  ],
  'Kinetic strike': [
    { title: 'Tag', design: orbitalTag, ms: kineticTiming.tag, still: .5 },
    { title: 'Damage', design: orbitalHit, ms: kineticTiming.hit, still: .56 },
    { title: 'Flatline', design: orbitalFatal, ms: finaleMs('flatline') * kineticTiming.fatalSpan, still: .755 },
  ],
} as const
type Outcome = typeof outcomes[keyof typeof outcomes][number]

function RevealSample({ id, name, take, outcome }: PreviewProps & { take: number; outcome?: Outcome }) {
  const { reduce } = useMotionPreferences()
  const art = useCardArt()
  const face = useRef<HTMLSpanElement>(null)
  const played = useRef(0)
  useLayoutEffect(() => {
    const card = face.current!
    // Restoring motion after a preference change must not replay an old click.
    const animate = take !== played.current && !reduce
    played.current = take
    if (animate && cards[id].type === 'asset') {
      // Rez the installed card in place, just as the Corp sees it.
      const rez = showRootPower(card, { from: { uid: id, id, facedown: true }, viewer: 'corp', rezzedId: id },
        art, { [id]: name })
      const layer = card.querySelector('.rootPower')
      return () => { rez?.cancel(); layer?.remove() }
    }
    const flight = cardFlight('animationPreview')
    const { peak, peakScale, settle, release, face: reveal } = cardReveal
    if (animate) {
      flight.fx(card, [
        { transform: cards[id].type === 'hardware' ? 'translateY(38%) rotate(-9deg) scale(.64)' : 'translateY(38%) scale(.64)',
          opacity: 0, easing: 'ease' },
        { transform: 'scale(' + peakScale + ')', opacity: 1, offset: peak / settle, easing: 'ease' },
        { transform: 'none' },
      ], settle)
    }
    if (outcome) drawAccent(outcome.design(), card, (el, frames) => flight.fx(el, frames, outcome.ms, reveal))
    else accentPlay(id, name, card, flight, 1, 2)
    if (!animate) for (const move of flight.moves) {
      move.pause()
      move.currentTime = duration(reveal + (outcome ? outcome.ms * outcome.still : (release - reveal) * .6))
    }
    return () => {
      for (const move of flight.moves) move.cancel()
      card.querySelectorAll('.playAccent').forEach(el => el.remove())
    }
  }, [id, name, take, reduce, art, outcome])
  return <span className="animationStage" data-sample={!take || undefined} aria-hidden="true">
    <span ref={face} className="playFace"><img className="cardart" src={art(cards[id].art)} alt="" /></span>
  </span>
}

export function Preview(props: PreviewProps) {
  const { t } = useLanguage()
  const { reduce } = useMotionPreferences()
  const [take, play] = useState(0)
  const [index, pick] = useState(0)
  const variants = props.name === 'Undertow' || props.name === 'Kinetic strike' ? outcomes[props.name] : undefined
  const outcome = variants?.[index]
  const action = reduce
    ? <DisabledButton label={t('Preview')} reason={t('Reduced motion is on. Previews show a still image.')}>
      <Glyph name="pause" />{t('Reduced motion')}
    </DisabledButton>
    : <button aria-label={t('Preview')} title={outcome ? t('Preview') : undefined} onClick={() => play(n => n + 1)}>
      <Glyph name="play" />{!outcome && t('Preview')}
    </button>
  return <div className="animationPreview">
    <RevealSample {...props} outcome={outcome} take={take} />
    {outcome && variants ? <div className="previewTools">
      <label className="previewOutcome">
        <span aria-hidden="true">{t(outcome.title)}</span><Glyph name="chevron" />
        <select aria-label={t('Outcome')} value={index} onChange={e => { pick(Number(e.target.value)); play(n => n + 1) }}>
          {variants.map((variant, i) => <option key={variant.title} value={i}>{t(variant.title)}</option>)}
        </select>
      </label>
      {action}
    </div> : action}
  </div>
}

export function AnimationPicker({ current, select, rewards, side = 'runner', actions }: {
  rewards: string[]
  current: CardAnimations; select: (edits: CardAnimations) => void; side?: Side
  actions?: ReactNode
}) {
  const { t, card } = useLanguage()
  const group = useId()
  const [id, pick] = useState(() => animatedCards.find(k => cards[k].side === side) ?? animatedCards[0])
  const [inspect, inspectLocked] = useState<CardAnimation>()
  const locked = (option: CardAnimation) => !rewards.includes(animationGoals[option].id)
  const preview = inspect && locked(inspect) ? inspect : undefined
  const challenge = preview && animationGoals[preview]
  const name = preview ?? current[id]
  const reset = <button className="bare animationReset" disabled={visibleLimit(!animatedCards.some(k => current[k]), 'unchanged')}
    onClick={() => { inspectLocked(undefined); select(Object.fromEntries(animatedCards.map(k => [k, undefined]))) }}>
    <Glyph name="undo" />{t('Reset all animations')}
  </button>
  const panel = <div className="animationPanel">
    <section className={'animationPicker ' + cards[id].side} aria-label={t('Card animations')}>
      <AnimationCards id={id} current={current} rewards={rewards}
        pick={k => { pick(k); inspectLocked(undefined) }} />
      <fieldset key={id} className="animationOptions" aria-label={cardLabel(card(cards[id]).title)}>
        {[undefined, ...cardAnimations[id]].map(option => {
          const title = t(option ?? 'Standard reveal')
          const goal = option && animationGoals[option]
          const label = <>
            {goal ? <Badge id={goal.id} /> : <span className="pcPlayThumb"><Glyph name="play" /></span>}
            <span>{title}</span>
          </>
          return option && locked(option)
            ? <button key={option} aria-pressed={option === preview} aria-label={title}
                aria-description={t('Locked') + ' · ' + t('Preview only')} onClick={() => inspectLocked(option)}>
                {label}<Glyph name="lock" />
              </button>
            : <label key={option ?? 'standard'}>
                {label}
                <input type="radio" name={group} checked={option === current[id]} aria-label={title}
                  onClick={() => inspectLocked(undefined)}
                  onChange={() => { inspectLocked(undefined); select({ [id]: option }) }} />
              </label>
        })}
      </fieldset>
      {challenge && <div className="animationGoal" role="status">
        <strong><Glyph name="lock" /> {t(challenge.title)} · {t('Preview only')}</strong>
        <p>{t(challenge.description, { card: card(cards[id]).title })} {'winReminder' in challenge && t(challenge.winReminder)}</p>
      </div>}
      <Preview key={id + name} id={id} name={name} />
      {!actions && reset}
    </section>
  </div>
  return actions ? <>{panel}<div className="animationActions">{reset}{actions}</div></> : panel
}

type Props = { profile: PlayerProfile; side: Side; status?: string }

function AnimationDialog({ profile, side, status, close }: Props & { close: () => void }) {
  const { t } = useLanguage()
  const [edits, edit] = useState<CardAnimations>({})
  const saved = profile.cardAnimations
  const current = { ...saved, ...edits }
  const actions = <>
    {status && <small role="status">{status}</small>}
    <div>
      <button className="bare" onClick={e => dismissMenu(e.currentTarget, close)}>{t('Cancel')}</button>
      <button className="primary" disabled={visibleLimit(animatedCards.every(k => saved[k] === current[k]), 'unchanged')}
        onClick={e => { profile.setAppearance({ cardAnimations: edits }); dismissMenu(e.currentTarget, close) }}>{t('Save')}</button>
    </div>
  </>
  return <Modal menu label={t('Card animations')} close={close}>
    <h2 className="appearanceHeading" aria-label={t('Card animations')}>{t('Card animations')}
      <SettingsHelp id="room-animations" label={t('Card animations')} help={t(animationHelp)} />
    </h2>
    <AnimationPicker side={side} current={current} rewards={profile.rewards} actions={actions}
      select={change => edit(prev => ({ ...prev, ...change }))} />
  </Modal>
}

export function AnimationSettings(props: Props) {
  const { t } = useLanguage()
  const [open, show] = useState(false)
  return <>
    <button className="animationSettings bare" aria-haspopup="dialog" aria-label={t('Card animations')}
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      <Glyph name="play" />{t('Card animations')}
    </button>
    {open && <AnimationDialog {...props} close={() => show(false)} />}
  </>
}
