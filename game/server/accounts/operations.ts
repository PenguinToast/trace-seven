// Resolve only exact method/path pairs. Unknown paths and query strings must
// never become operation names, including when transport rejects a request.
const posts = [
  'register', 'login', 'email', 'request-verification', 'verification-details', 'display-name',
  'password', 'logout', 'logout-all', 'profile', 'code', 'recover',
] as const

export function accountOperation(method: string | undefined, path: string) {
  if (method === 'POST') return posts.find(op => path === '/api/' + op) ?? 'other'
  if (method === 'GET') {
    if (path === '/api/account') return 'account'
    if (path === '/api/account/google/start') return 'google_start'
    if (path === '/api/account/google/callback') return 'google_callback'
  }
  return 'other'
}
