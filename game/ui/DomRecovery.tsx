import { Component, type ErrorInfo, type ReactNode } from 'react'
import { browserErrors } from './browserErrors.ts'

// A browser tool can move a node between renders. Rebuild the affected
// surface from current props. Keep the connection and pending actions above
// this boundary so a repair never starts another session or resends a move.
export class DomRecovery extends Component<{ children: ReactNode; retry: string }> {
  state = { broken: false }
  private retryAfter = 0

  static getDerivedStateFromError(error: unknown) {
    if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error
    return { broken: true }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    browserErrors.reportReact(error, info)
    // A tool that rewrites every new tree must not start a remount loop.
    const now = performance.now()
    if (now < this.retryAfter) return
    this.retryAfter = now + 5000
    this.setState({ broken: false })
  }

  render() {
    if (!this.state.broken) return this.props.children
    return <main className="onlineGate" role="alert">
      <button onClick={() => this.setState({ broken: false })}>{this.props.retry}</button>
    </main>
  }
}
