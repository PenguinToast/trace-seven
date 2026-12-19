import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { cards } from '../../catalog.ts'
import type { Creation, OwnPlayerCard, PlayerCard, PlayerPrivacy, SoloMilestones } from '../../playerCard.ts'
import { Frame, SignInPrompt, type SessionFrame } from '../Frame.tsx'
import { homeArt } from '../art/sources.ts'
import { useCardArt } from '../cards/artwork.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { DisabledButton } from '../DisabledButton.tsx'
import { rpc } from '../client.ts'
import { useLanguage } from '../i18n/language.tsx'
import { levels as securityLevels } from '../heistSymbols.ts'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { levels } from '../puzzleLibrary.ts'
import { AchievementLink, Achievements } from '../achievements.tsx'
import { Personalize, ProfileBanner } from './Personalize.tsx'
import { Audience, PlayerLink, PreviewButton, PrivacyEditor, type PrivacyDraft } from './PlayerPrivacy.tsx'
import { PlayerRecords } from './PlayerRecords.tsx'
import { syncIssue } from './player.tsx'
import './playerCard.css'

const modes = { multi: 'Multiplayer', skirmish: 'Skirmish', solo: 'Solo progress', created: 'Creations' } as const
type Mode = keyof typeof modes

function Progress({ solo }: { solo: SoloMilestones }) {
  const { t } = useLanguage()
  const items = [
    [homeArt.welcome.painting, t('Lessons'), solo.lessons + ' / ' + solo.course],
    [homeArt.puzzles.tile, t('Official puzzles'), solo.solved + ' / ' + solo.official + ' ' + t('solved'),
      solo.daily === undefined ? '' : t('Daily three') + ' · ' + solo.daily + ' / 3'],
    [homeArt.camp.tile, t('Second Shift'), solo.chapter ? t('Chapter {n}', { n: solo.chapter }) : t('No progress')],
    [homeArt.heist.tile, t('Heist'), t('Security {0}', { 0: securityLevels[solo.security - 1] }),
      t('{n} of {total} Runners unlocked', { n: solo.runners, total: solo.roster })],
  ]
  return <div className="pcProgress">{items.map(([src, label, value, detail]) =>
    <section key={src}><img alt="" src={src} /><small>{label}</small><h3>{value}</h3>{detail && <span>{detail}</span>}</section>
  )}</div>
}

function Creations({ entries, frame }: { entries: Creation[]; frame: SessionFrame }) {
  const { t, locale } = useLanguage()
  const art = useCardArt()
  const captions = { players: 'Players', solvers: 'Solvers', rewinds: 'Rewinds', restarts: 'Restarts' } as const
  if (!entries.length) return <p className="pcNoData"><Glyph name="puzzles" />{t('No public puzzles yet.')}</p>
  return <><p>{t('Current public editions')}</p>
    {entries.map(p => <button key={p.id} className="pcCreation" onClick={() => frame.nav.browsePuzzles({ section: 'play', id: p.id })}>
      {cards[p.art] && <span className="pcArt"><img alt="" loading="lazy" src={art(cards[p.art].art)} /></span>}
      <span className="pcStack"><strong dir="auto">{p.title}</strong>
        <span>{t(sideName(p.side))} · {t(levels[p.difficulty - 1])}</span></span>
      <span className="pcCounts">{(Object.keys(captions) as (keyof typeof captions)[]).map(k =>
        <span key={k} className="pcStack"><strong>{p.stats[k].toLocaleString(locale)}</strong>{t(captions[k])}</span>)}</span>
      <Glyph name="chevron" />
    </button>)}</>
}

function Card({ frame, card, privacy, tools, choice: [selected, select] }: {
  frame: SessionFrame; card: PlayerCard; privacy?: PlayerPrivacy; tools?: ReactNode
  choice: [Mode | undefined, (mode: Mode) => void]
}) {
  const { t } = useLanguage()
  const visible = (Object.keys(modes) as Mode[]).filter(k => card[k] !== undefined)
  const mode = selected && visible.includes(selected) ? selected : visible[0]
  const audience = privacy?.[mode] ? privacy.audience : 'private'
  const record = mode === 'multi' || mode === 'skirmish' ? card[mode] : undefined
  return <>
    <ProfileBanner name={card.name} art={privacy ? frame.profile.art : card.art}
      status={privacy && <Audience audience={privacy.audience} />} tools={tools}>
      {visible.length > 1 && <ChoiceGroup className="pcModes" value={mode} role="group" aria-label={t('Player profile')}>
        {visible.map(k => <button key={k} aria-pressed={k === mode} onClick={() => select(k)}>{t(modes[k])}</button>)}
      </ChoiceGroup>}
    </ProfileBanner>
    {mode && <section key={mode} className="pcBody">
      <div className="pcRow pcHeading">
        <h2>{t(mode === 'solo' ? 'Solo progress' : mode === 'created' ? 'Published puzzles'
          : visible.length > 1 ? 'Lifetime record' : mode === 'multi' ? 'Multiplayer record' : 'Skirmish record')}</h2>
        {privacy && privacy.audience !== 'private' && <Audience audience={audience} />}
        {!!record?.both.games && <span>{t('Games · {n}', { n: record.both.games })}</span>}
      </div>
      {record && <PlayerRecords records={record} frame={frame} privacy={privacy && { ...privacy, audience }} />}
      {mode === 'solo' && card.solo && <Progress solo={card.solo} />}
      {mode === 'created' && card.created && <Creations entries={card.created} frame={frame} />}
    </section>}
  </>
}

function LoadState({ online, error, retry }: { online: boolean; error?: string; retry(): void }) {
  const { t, diagnostic } = useLanguage()
  return <div className="pcEmpty">{online && error ? <>
    <p role="alert">{diagnostic(error)}</p><button onClick={retry}>{t('Try again')}</button>
  </> : <p role="status">{t(online ? 'Loading…' : 'Reconnecting…')}</p>}</div>
}

// Preview and shared links render only the server's visitor response.
// No client-side mask of the owner's match history, identity list or saves.
function Visitor({ frame, playerKey, privacy }: { frame: SessionFrame; playerKey?: string; privacy?: PlayerPrivacy }) {
  const { t } = useLanguage()
  const { online } = frame.conn
  const choice = useState<Mode>()
  const [card, setCard] = useState<PlayerCard | null>()
  const [error, report] = useState('')
  const [attempt, retry] = useState(0)
  useEffect(() => {
    let active = true
    setCard(undefined)
    report('')
    if (!online) return
    const request = privacy ? rpc<PlayerCard | null>('previewPlayerCard', { privacy })
      : playerKey ? rpc<PlayerCard | null>('visitPlayerCard', { key: playerKey }) : Promise.resolve(null)
    request.then(value => { if (active) setCard(value) }, e => { if (active) report(e.message) })
    const refresh = () => { if (!document.hidden) retry(n => n + 1) }
    document.addEventListener('visibilitychange', refresh)
    return () => { active = false; document.removeEventListener('visibilitychange', refresh) }
  }, [online, playerKey, privacy, attempt])
  if (!online || card === undefined) return <LoadState online={online} error={error} retry={() => retry(n => n + 1)} />
  return card ? <Card frame={frame} card={card} choice={choice} />
    : <div className="pcEmpty" role="status"><Glyph name="lock" /><h2>{t('Profile unavailable')}</h2></div>
}

export function PlayerCardScreen({ frame, playerKey }: { frame: SessionFrame; playerKey?: string }) {
  const { t } = useLanguage()
  const { nav, profile, conn, account } = frame
  const choice = useState<Mode>()
  const [card, setCard] = useState<OwnPlayerCard>()
  const [draft, setDraft] = useState<PrivacyDraft>()
  const [preview, showPreview] = useState(false)
  const [link, showLink] = useState(false)
  const [error, report] = useState('')
  const [busy, setBusy] = useState(false)
  const [revision, refresh] = useState(0)
  const screen = useRef<HTMLElement>(null)
  const owner = playerKey === undefined && !!conn.user
  const tab = owner && nav.route.page === 'profile' ? nav.route.profileTab : undefined
  const panel = tab === 'heist' ? 'achievements' : tab ?? (preview ? 'preview' : draft ? 'privacy' : '')
  const previous = useRef('')
  useLayoutEffect(() => {
    if (previous.current === panel || (!card && !tab)) return
    const last = previous.current
    previous.current = panel
    window.scrollTo(0, 0)
    screen.current?.scrollTo(0, 0)
    const target = screen.current?.querySelector<HTMLButtonElement>('[data-pc="' + last + '"]')
    ;(target ?? screen.current)?.focus({ preventScroll: true })
  }, [panel, card, tab])

  useEffect(() => {
    if (!owner || !conn.online || panel || busy) return
    let active = true
    report('')
    rpc<OwnPlayerCard>('playerCard').then(data => { if (active) setCard(data) }, e => {
      if (active) { setCard(undefined); report(e.message) }
    })
    const resume = () => { if (!document.hidden) refresh(n => n + 1) }
    document.addEventListener('visibilitychange', resume)
    return () => { active = false; document.removeEventListener('visibilitychange', resume) }
  }, [owner, conn.online, panel, busy, revision])

  function back() {
    if (busy) return
    if (tab) nav.leaveProfileTab()
    else if (preview) showPreview(false)
    else if (draft) { report(''); setDraft(undefined) }
    else if (nav.route.profileBack) history.back()
    else nav.go('home')
  }
  // Tapping a choice can leave focus on the document or the Back button.
  // Let any open dialog or tooltip handle its own Escape first.
  useEffect(() => {
    if (!panel) return
    const escape = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing || document.querySelector('dialog[open], :popover-open')) return
      e.preventDefault()
      back()
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [panel, back])
  async function save() {
    if (!draft || busy) return
    setBusy(true)
    report('')
    try {
      await rpc('setPlayerPrivacy', draft)
      setCard(undefined)
      setDraft(undefined)
    } catch (e) { report((e as Error).message) }
    finally { setBusy(false) }
  }

  const previewReason = !conn.online ? 'Reconnecting…' : profile.dirty ? syncIssue(profile, true) : undefined
  const linkLabel = <><Glyph name="link" />{t('Profile link')}</>
  const tools = card && <>
    <AchievementLink frame={frame} />
    <button data-pc="personalize" onClick={() => nav.browseProfile('personalize')}><Glyph name="edit" />{t('Personalize')}</button>
    <button data-pc="privacy" onClick={() => setDraft({ privacy: card.privacy, revision: card.revision, rotate: false })}>
      <Glyph name="lock" />{t('Privacy')}</button>
    <PreviewButton reason={previewReason} pending={profile.dirty} preview={() => showPreview(true)} />
    {card.key && (conn.online
      ? <button aria-haspopup="dialog" onClick={() => showLink(true)}>{linkLabel}</button>
      : <DisabledButton label={t('Profile link')} reason={t('Reconnecting…')}>{linkLabel}</DisabledButton>)}
  </>
  let body: ReactNode
  if (playerKey !== undefined) body = <Visitor frame={frame} playerKey={playerKey} />
  else if (tab && conn.lobbyReady && conn.user) body = tab === 'personalize'
    ? <Personalize name={conn.user} profile={profile} nav={nav} />
    : <Achievements key={tab} frame={frame} heist={tab === 'heist'} />
  else if (!card || tab) body = <LoadState online={conn.online} error={error} retry={() => refresh(n => n + 1)} />
  else if (preview) body = <>
    <div className="pcRow pcPreview"><strong><Glyph name="watch" /> {t(draft ? 'Unsaved preview' : 'Visitor preview')}</strong>
      <button className="bare" onClick={back}><Glyph name="back" />{t(draft ? 'Privacy' : 'My profile')}</button>
    </div>
    {(draft?.privacy ?? card.privacy).audience === 'private'
      ? <div className="pcEmpty"><Glyph name="lock" /><h2>{t('Profile unavailable')}</h2>
        <p>{t('Only you can open your profile.')}</p></div>
      : <Visitor frame={frame} privacy={draft?.privacy} playerKey={card.key} />}
  </>
  else if (draft) body = <PrivacyEditor draft={draft} set={setDraft} saved={card.privacy} busy={busy}
    online={conn.online} error={error} cancel={back} save={save} preview={() => showPreview(true)} />
  else body = <>
    <Card frame={frame} card={card} choice={choice} privacy={card.privacy} tools={tools} />
    {link && card.key && <PlayerLink key={card.key} audience={card.privacy.audience} playerKey={card.key} close={() => showLink(false)} />}
  </>
  const title = !owner ? 'Player profile' : tab === 'personalize' ? 'Personalize' : tab ? 'Achievements' : 'My profile'
  return <Frame {...frame} title={title} back={back}>
    {!owner && playerKey === undefined ? <main className="onlineGate"><SignInPrompt account={account} reason="profile" /></main>
      : <main ref={screen} tabIndex={-1} aria-label={t('Player profile')} className="playerCard" data-panel={panel}>
        <div className="pcInner">{body}</div></main>}
  </Frame>
}
