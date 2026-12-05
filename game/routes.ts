// The server serves the game shell only at paths the browser can open.
// Invite, spectator and replay access keys stay in the URL fragment.
const menus = {
  home: '/',
  camp: '/campaign',
  practice: '/skirmish',
  safehouse: '/heist/safehouse',
  heist: '/heist',
  puzzles: '/puzzles',
  lobby: '/multiplayer',
  deck: '/decks',
  archive: '/history',
  admin: '/admin',
}
export type Menu = keyof typeof menus
export type PagePath =
  | { page: Menu; room?: string }
  | { page: 'table'; match: string; replay?: boolean }
  | { page: 'shared'; match: string }

const pages = new Map(Object.entries(menus).map(([page, path]) => [path, page as Menu]))
pages.set('/index.html', 'home')

export function validPathId(value: unknown): value is string {
  return typeof value === 'string' && /^[A-Za-z0-9_-]{1,80}$/.test(value)
}

export function pagePath(route: PagePath): string {
  if (route.page === 'table' || route.page === 'shared') {
    if (!validPathId(route.match)) return menus.home
    if (route.page === 'shared') return '/replay/' + route.match
    return '/match/' + route.match + (route.replay ? '/replay' : '')
  }
  if ((route.page === 'lobby' || route.page === 'deck') && validPathId(route.room))
    return '/multiplayer/' + route.room + (route.page === 'deck' ? '/decks' : '')
  return menus[route.page]
}

export function parsePath(pathname: string): PagePath | undefined {
  if (!pathname.startsWith('/')) return
  const path = pathname.length > 2 && pathname.endsWith('/') ? pathname.slice(0, -1) : pathname
  const page = pages.get(path)
  if (page) return { page }
  const [, section, id, subpage, extra] = path.split('/', 5)
  if (extra !== undefined || !validPathId(id)) return
  if (section === 'multiplayer') {
    if (subpage === undefined) return { page: 'lobby', room: id }
    if (subpage === 'decks') return { page: 'deck', room: id }
  }
  if (section === 'match') {
    if (subpage === undefined) return { page: 'table', match: id }
    if (subpage === 'replay') return { page: 'table', match: id, replay: true }
  }
  if (section === 'replay' && subpage === undefined) return { page: 'shared', match: id }
}
