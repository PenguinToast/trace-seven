import { MatchArtwork } from './cards/artwork.ts'
import { catalogKey } from './i18n/messages.ts'
import { pending } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { Component, useEffect, useLayoutEffect, useState } from 'react'
import { replaySignIn, type Brief, type ReplayResponse, type Snapshot } from '../protocol.ts'
import { Frame, PlayNavigation, SignInPrompt, type SessionFrame } from './Frame.tsx'
import { useTableAudio } from './audio.ts'
import { useFileReview } from './table/Review.tsx'
import { Table } from './table/Table.tsx'
import { openReplay, replayOptions, type ReplayFile } from './table/replayFile.ts'
import { rpc } from './client.ts'
import { useReplayAddress } from './useReplayAddress.ts'
import { useReplayRefresh } from './ReleaseNotes.tsx'

type Props = { frame: SessionFrame; file: ReplayFile }

export function SharedReplayScreen({ frame, match, accessKey }: { frame: SessionFrame; match: string; accessKey: string }) {
  const { t: tr } = useLanguage()
  const [file, ready] = useState<ReplayFile>()
  const [error, report] = useState('')
  const [retry, again] = useState(0)
  const offerRefresh = useReplayRefresh()
  const { online } = frame.conn
  const { route } = frame.nav
  const legacyMove = route.page === 'shared' && route.legacy ? route.move : undefined
  useEffect(() => {
    if (!online || file) return
    if (!accessKey) return report('This link is incomplete. Ask the player to copy the full replay link.')
    let active = true
    report('')
    rpc<ReplayResponse>('linkedReplay', { match, key: accessKey, legacyMove, ...replayOptions }).then(openReplay).then(
      result => { if (active) ready(result) },
      e => { if (active) report(offerRefresh(e) ?? e.message) },
    )
    return () => { active = false }
  }, [online, file, match, accessKey, legacyMove, retry])
  if (file) return <ReplayFileScreen frame={frame} file={file} />
  const home = () => frame.nav.go('home')
  return <Frame {...frame} title={tr("Shared replay")} back={home}>
    {error === replaySignIn ? <main className="onlineGate"><SignInPrompt account={frame.account} reason="replay" /></main>
      : <main className="sheet">
        {error ? <>
          <h2>{tr('Can’t open this replay')}</h2>
          <p role="alert">{tr(catalogKey(error))}</p>
          {accessKey && <button onClick={() => again(n => n + 1)} disabled={pending(!online)}>{tr('Try again')}</button>}
          <button onClick={home}>{tr('Home')}</button>
        </> : <p role="status">{online ? tr('Loading shared replay…') : tr('Connecting…')}</p>}
      </main>}
  </Frame>
}

function useFileNavigation({ nav }: SessionFrame) {
  const { t } = useLanguage()
  if (nav.route.page === 'admin') return {
    title: t('Admin replay') + (nav.route.adminTable?.report ? ' · ' + nav.route.adminTable.report : ''),
    destination: 'Admin', back: nav.returnToAdmin,
  }
  const linked = nav.route.page === 'shared'
  return {
    title: t(linked ? 'Shared replay' : 'Local replay'),
    destination: linked ? 'Home' : 'Match history',
    back: () => nav.go(linked ? 'home' : 'archive'),
  }
}

// No seat, room, engine or server commands. Only the saved perspective
// supplies board positions, log entries and animations.
function Player({ frame, file }: Props) {
  const { tape } = file
  const { title, destination, back } = useFileNavigation(frame)
  const brief: Brief = {
    id: 'file', title, at: 0, branch: tape.branch, revision: tape.views.length - 1,
    side: tape.views[0].side, winner: tape.views.at(-1)?.winner,
    shared: false, share: false, rematch: false,
  }
  const route = frame.nav.route
  const review = useFileReview(brief, file, back, route)
  useReplayAddress(route, review.playback)
  const snap: Snapshot = {
    brief, view: review.shown!, undo: false, perspective: tape.perspective,
    cardBacks: tape.cardBacks, cardAnimations: tape.cardAnimations, spectator: { corp: '', runner: '' },
  }
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [])
  useTableAudio(snap, review)
  return <MatchArtwork snap={snap} tape={tape}><Frame {...frame} title={title} back={back} shown={snap.view}>
    <Table snap={snap} review={review} result={null}
      navigation={{ render: (close, log) => <PlayNavigation
        {...{ frame, title, back, close, log }} side={snap.view.side} destination={destination}
      /> }}
    />
  </Frame></MatchArtwork>
}

// Even a structurally valid recording can contain inconsistent positions.
function ReplayFailure({ frame }: { frame: SessionFrame }) {
  const { t } = useLanguage()
  const { title, destination, back } = useFileNavigation(frame)
  return <Frame {...frame} title={title} back={back}>
    <main className="sheet">
      <p role="alert">{t('This version of Trace Seven can’t display a position in this replay.')}</p>
      <button onClick={back}>{t(catalogKey(destination))}</button>
    </main>
  </Frame>
}

export class ReplayFileScreen extends Component<Props> {
  state = { failed: false }
  static getDerivedStateFromError() { return { failed: true } }

  render() {
    if (!this.state.failed) return <Player {...this.props} />
    return <ReplayFailure frame={this.props.frame} />
  }
}
