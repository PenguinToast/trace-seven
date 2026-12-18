import { useEffect, useId, useState } from 'react'
import { createPortal } from 'react-dom'
import { animationAchievements, type AnimationAchievement } from '../achievements.ts'
import { cards } from '../catalog.ts'
import { systemIds } from '../heist/systems.ts'
import type { PlayerProfile } from './account/player.tsx'
import { AnimationDialog } from './cards/AnimationPicker.tsx'
import { CardGallery, collectedArt } from './heistArt.tsx'
import { Glyph } from './icons.tsx'
import { useLanguage } from './i18n/language.tsx'
import { Modal } from './shared.tsx'
import './achievements.css'

const marks: Record<AnimationAchievement['id'], string> = {
  full_house: 'M21 18h22v28H21z M17 23l-6 2 6 18m30-20 6 2-6 18 M32 25l5 7-5 7-5-7z',
  all_in: 'M32 15a17 17 0 1 1-.01 0z M32 20a12 12 0 1 1-.01 0z M32 16v4m0 24v4M16 32h4m24 0h4 M36 26h-8v6h5a3 3 0 0 1 0 6h-5',
  bull_run: 'M16 36l10-11 9 7 13-13m-9 0h9v9M21 40v4m7-10v10m7-6v6m7-12v12',
  triple_lock: 'M32 17l15 8v14l-15 8-15-8V25z M32 25a7 7 0 1 1-.01 0z M32 17v8m6 10 9 4m-21-4-9 4 M32 30v4',
}

function Badge({ id }: { id: AnimationAchievement['id'] }) {
  return <svg className="achievementBadge" aria-hidden="true" viewBox="0 0 64 64" fill="none" stroke="currentColor">
    <path d="M32 2 59 17v30L32 62 5 47V17z" fill="currentColor" fillOpacity=".09" />
    <path d="M9 28v-9L32 6l23 13v9M9 36v9l23 13 23-13v-9" opacity=".55" />
    <path d={marks[id]} strokeWidth="2.2" strokeLinejoin="round" strokeLinecap="round" />
  </svg>
}

function Reward({ goal, profile, compact }: {
  goal: AnimationAchievement; profile: PlayerProfile; compact?: boolean
}) {
  const { t, card } = useLanguage()
  const [open, show] = useState(false)
  const info = useId()
  const earned = profile.rewards.includes(goal.id)
  const print = cards[goal.card]
  return <>
    <button className={'achievement ' + print.side} data-earned={earned || undefined}
      aria-label={t(goal.title)} aria-describedby={info} aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      <Badge id={goal.id} />
      <span id={info}>
        <strong>{t(goal.title)}</strong>
        {!compact && <span>{t(goal.description, { card: card(print).title })}</span>}
        <span className="achievementReward">
          <Glyph name={earned ? 'check' : 'lock'} />
          {t(goal.design)} · {t(earned ? 'Unlocked' : 'Locked')} <Glyph name="chevron" />
        </span>
      </span>
    </button>
    {open && createPortal(<AnimationDialog profile={profile} initial={goal} close={() => show(false)} />, document.body)}
  </>
}

export function Achievements({ profile }: { profile: PlayerProfile }) {
  const { t } = useLanguage()
  const [tab, select] = useState<'animations' | 'heist'>()
  const animations = animationAchievements.filter(goal => profile.rewards.includes(goal.id)).length
  const art = collectedArt(profile.cardStyles).length
  const total = animationAchievements.length + systemIds.length
  return <>
    <button className="achievementOpen" aria-label={t('Achievements')} aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); select('animations') }}>
      <Glyph name="trophy" />{t('Achievements')} <span>{animations + art}/{total}</span>
    </button>
    {tab && createPortal(<Modal label={t('Achievements')} close={() => select(undefined)}>
      <section className="achievements">
        <h2>{t('Achievements')}</h2>
        <div className="achievementTabs" role="group" aria-label={t('Achievements')}>
          <button aria-label={t('Card animations')} aria-pressed={tab === 'animations'} onClick={() => select('animations')}>
            {t('Card animations')} <b>{animations}/{animationAchievements.length}</b>
          </button>
          <button aria-label={t('Heist')} aria-pressed={tab === 'heist'} onClick={() => select('heist')}>
            {t('Heist')} · {t('Overdrive')} <b>{art}/{systemIds.length}</b>
          </button>
        </div>
        {tab === 'animations' ? <>
          <p>{t('Earn these in Skirmish or multiplayer. Unlocks last across games.')}</p>
          <div className="achievementList">
            {animationAchievements.map(goal => <Reward key={goal.id} goal={goal} profile={profile} />)}
          </div>
        </> : <CardGallery choice={profile} />}
      </section>
    </Modal>, document.body)}
  </>
}

export function AchievementAwards({ profile, ids }: { profile: PlayerProfile; ids: string[] }) {
  const { t } = useLanguage()
  const earned = animationAchievements.filter(goal => ids.includes(goal.id))
  if (!earned.length) return null
  return <section className="achievementNotice">
    <strong role="status">{t('Achievement unlocked')}</strong>
    {earned.map(goal => <Reward key={goal.id} goal={goal} profile={profile} compact />)}
  </section>
}

export function PendingAchievements({ ids, owned }: { ids: string[]; owned: string[] }) {
  const { t } = useLanguage()
  const names = animationAchievements.filter(a => ids.includes(a.id) && !owned.includes(a.id))
    .map(a => t(a.title)).join(' · ')
  const [visible, show] = useState(true)
  useEffect(() => {
    show(true)
    const timer = setTimeout(() => show(false), 4300)
    return () => clearTimeout(timer)
  }, [names])
  return names && visible ? <aside className="achievementPending" role="status">
    <Glyph name="trophy" /><span><strong>{names}</strong> · {t('Win this match to unlock')}</span>
  </aside> : null
}
