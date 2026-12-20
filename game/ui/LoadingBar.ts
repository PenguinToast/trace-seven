import { createElement as h } from 'react'
import { WordmarkArt } from './wordmark.ts'
import type { Translate } from './i18n/messages.ts'

// The surrounding live region describes the work. Transfer, evaluation and
// connecting have no shared denominator, so the bar doesn't claim a percent.
export function LoadingBar() {
  return h('span', { className: 'loadingBar', 'aria-hidden': true })
}

export function OpeningRetry({ t }: { t: Translate }) {
  return h('div', { className: 'openingRetry', 'data-nosnippet': true },
    h('button', { type: 'button' }, t('Refresh game')))
}

export function OpeningGame({ t, connecting = false }: { t: Translate; connecting?: boolean }) {
  return h('main', { className: 'openingGame', role: 'status' },
    h(WordmarkArt), h(LoadingBar),
    h('span', { className: 'openingLabel' }, t(connecting ? 'Connecting…' : 'Loading…')),
    h(OpeningRetry, { t }))
}
