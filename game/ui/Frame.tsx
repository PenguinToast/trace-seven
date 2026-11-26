import type { ReactNode } from 'react'
import type { View } from '../types.ts'
import type { Chapter } from '../story/index.ts'
import { BuildBadge } from './ReleaseNotes.tsx'
import { AccountButton } from './account.tsx'
import type { SessionControl, useProfile } from './profile.ts'
import type { useVoiceSettings } from './audio.ts'
import type { Connection } from './client.ts'
import type { Navigation } from './navigation.ts'
import { Learn } from './campaign/learning.tsx'
import { BoardJumps } from './table/BoardJumps.tsx'
import { Guide } from './table/Guide.tsx'
import { Modal, Icon, Mark, Settings } from './shared.tsx'

export type SessionFrame = {
  account: SessionControl
  conn: Connection
  profile: ReturnType<typeof useProfile>
  nav: Navigation
  audio: ReturnType<typeof useVoiceSettings>
}

export function Frame({
  account, conn, profile, nav, audio, title, children, shown, guideChapter, opponentOffline,
  back = () => nav.go('home'),
}: SessionFrame & {
  title: string
  children?: ReactNode
  shown?: View
  guideChapter?: Chapter
  opponentOffline?: boolean
  back?: () => void
}) {
  const { route, popup, open, go, games, startLesson } = nav
  const { page } = route
  const { muted, mute, voices, setVoices } = audio
  return (
    <div className={'screen ' + page + 'Page'}>
      <div className="rain" />
      <nav>
        {page !== 'home' && (
          <button className="bare" aria-label="Back" onClick={back}>
            <Icon name="back" />
          </button>
        )}
        <button className="brand bare" onClick={() => go('home')}>
          <Mark />
          NETRUNNER
        </button>
        {page === 'home' && conn.release
          ? <BuildBadge info={conn.release} online={conn.online} />
          : <small className="context">{title}</small>}
        {shown && <BoardJumps side={shown.side} />}
        <span className="grow" />
        <small className={'signal ' + (!conn.online || opponentOffline ? 'off' : '')}>
          {!conn.online ? 'Reconnecting' : opponentOffline ? 'Opponent offline' : 'Connected'}
        </small>
        <AccountButton account={account} profile={profile} online={conn.online} />
        <button className="bare" aria-label="Field guide" title="Field guide" aria-haspopup="dialog" onClick={() => open('help')}>
          ?
        </button>
        <button className="bare" aria-label={muted ? 'Unmute' : 'Mute'} onClick={() => mute(!muted)}>
          <Icon name={muted ? 'mute' : 'sound'} />
        </button>
        <button className="bare" aria-label="Settings" onClick={() => open('settings')}>
          <Icon name="settings" />
        </button>
      </nav>
      {children}
      {popup === 'learn' && <Learn games={games} close={() => open(undefined)} play={startLesson} />}
      {popup && popup !== 'learn' && (
        <Modal close={() => open(undefined)}>
          {popup === 'help' ? (
            <Guide mission={shown?.mission?.id} chapter={guideChapter} goal={shown?.[shown.side].goal} />
          ) : (
            <Settings animation={conn.animation} voices={voices} setVoices={setVoices} />
          )}
        </Modal>
      )}
      {conn.error && (
        <button className="error" role="alert" onClick={() => conn.report('')}>
          {conn.error} ×
        </button>
      )}
    </div>
  )
}
