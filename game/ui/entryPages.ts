import { createElement as h } from 'react'
import { guidePaths } from '../routes.ts'
import { LoadingBar, OpeningRetry } from './LoadingBar.ts'
import { WordmarkArt } from './wordmark.ts'
import type { Translate } from './i18n/messages.ts'

// The Node build renders these same components into the public HTML. No
// session, language download or lobby connection is required to follow a link.
export function Connecting({ t, online, loading }: { t: Translate; online?: boolean; loading?: boolean }) {
  const [before, learn, first, practice, second, multiplayer, after] =
    t('*Learn both sides in nine guided lessons*, *practice against the AI*, or *play a friend*. Play solo for free without an account.').split('*')
  return h('div', { className: 'homeLoading' },
    h('span', { role: 'status', 'data-nosnippet': true }, h(LoadingBar), t(loading ? 'Loading…' : online ? 'Loading your games…' : 'Connecting…')),
    h('h1', null, t('Play Netrunner online')),
    h('p', null, before,
      h('a', { href: guidePaths.learn }, learn), first,
      h('a', { href: guidePaths.skirmish }, practice), second,
      h('a', { href: guidePaths.multiplayer }, multiplayer), after))
}

export function Opening({ t, boot, loading }: { t: Translate; boot?: boolean; loading?: boolean }) {
  return h('div', { className: boot ? 'openingHome' : 'screen homePage' },
    h('nav', null, h('span', { className: 'entryLogo' }, h(WordmarkArt))),
    h('main', { className: 'home' },
      h('section', { className: 'homeFocus' }, h(Connecting, { t, loading: boot || loading })),
      loading && h(OpeningRetry, { t })),
    boot && h(OpeningRetry, { t }))
}
