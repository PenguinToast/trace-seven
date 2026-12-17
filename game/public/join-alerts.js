// Notifications only. Requests and game updates always go to the network.
function returnAddress(token) {
  const url = new URL('/multiplayer', self.location.origin)
  if (typeof token === 'string' && /^[a-f0-9]{64}$/.test(token)) url.hash = 'joined=' + token
  return url.href
}

self.addEventListener('push', event => {
  const { token, body } = event.data.json()
  const navigate = returnAddress(token)
  event.waitUntil(self.registration.showNotification('Trace Seven', {
    body, tag: navigate, data: { token }, navigate, icon: '/trace-192.png',
  }))
})

// Browsers without notification navigation dispatch a click instead.
self.addEventListener('notificationclick', event => {
  event.notification.close()
  event.waitUntil(self.clients.openWindow(returnAddress(event.notification.data?.token)))
})
