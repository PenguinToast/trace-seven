import { Component, useLayoutEffect } from 'react'
import type { Brief, Snapshot } from '../protocol.ts'
import { Frame, PlayNavigation, type SessionFrame } from './Frame.tsx'
import { useTableAudio } from './audio.ts'
import { useFileReview } from './table/Review.tsx'
import { Table } from './table/Table.tsx'
import type { ReplayFile } from './table/replayFile.ts'

type Props = { frame: SessionFrame; file: ReplayFile }
const title = 'Local replay'

// No seat, room, engine or server commands. Only the saved perspective
// supplies board positions, log entries and animations.
function Player({ frame, file }: Props) {
  const { tape } = file
  const back = () => frame.nav.go('archive')
  const brief: Brief = {
    id: 'file', title, at: 0, branch: tape.branch, revision: tape.views.length - 1,
    side: tape.views[0].side, winner: tape.views.at(-1)?.winner,
    shared: false, share: false, rematch: false,
  }
  const review = useFileReview(brief, file, back)
  const { index } = review.playback!
  const snap: Snapshot = {
    brief, view: review.shown!, undo: false, perspective: tape.perspective,
    cardBacks: tape.cardBacks, spectator: { corp: '', runner: '' },
  }
  useLayoutEffect(() => { window.scrollTo(0, 0) }, [])
  useTableAudio(snap, review)
  return <Frame {...frame} title={title} back={back} shown={snap.view}>
    <Table snap={snap} review={review} result={null} logReplay={{ views: tape.views, index }}
      navigation={{ render: (close, log) => <PlayNavigation
        {...{ frame, title, back, close, log }} side={snap.view.side} destination="Match history"
      /> }}
    />
  </Frame>
}

// Even a structurally valid recording can contain inconsistent positions.
export class ReplayFileScreen extends Component<Props> {
  state = { failed: false }
  static getDerivedStateFromError() { return { failed: true } }

  render() {
    if (!this.state.failed) return <Player {...this.props} />
    const { frame } = this.props
    const back = () => frame.nav.go('archive')
    return <Frame {...frame} title={title} back={back}>
      <main className="sheet">
        <p role="alert">This version of Trace Seven can’t display a position in the file.</p>
        <button onClick={back}>Back to match history</button>
      </main>
    </Frame>
  }
}
