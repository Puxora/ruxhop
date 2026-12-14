// Cache only the immutable application shell, never an invitation, transfer or remote request.
const scope = self.registration.scope
const prefix = 'relayleaf:' + scope + ':'
const key = prefix + BUILD
const index = new URL('index.html', scope).href
const allowed = new Set(FILES.map((path) => new URL(path, scope).href))
self.addEventListener('install', (event) =>
  event.waitUntil(
    caches
      .open(key)
      .then((c) => c.addAll([...allowed].map((url) => new Request(url, { cache: 'reload' }))))
      .then(() => self.skipWaiting()),
  ),
)
self.addEventListener('activate', (event) =>
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys
          .filter((k) => k.startsWith(prefix) && k !== key)
          .slice(0, -1)
          .map((k) => caches.delete(k)),
      ),
    ),
  ),
)
self.addEventListener('fetch', (event) => {
  const req = event.request
  if (req.method !== 'GET') return
  const url = req.url === scope ? index : req.url
  const path = new URL(req.url)
  path.search = ''
  if (req.mode === 'navigate' && (path.href === scope || path.href === index)) {
    event.respondWith(
      fetch(req, { cache: 'no-store' }).catch(
        async () => (await (await caches.open(key)).match(index)) || Response.error(),
      ),
    )
    return
  }
  if (!allowed.has(url)) {
    if (url.startsWith(new URL('assets/', scope).href) && !new URL(url).search) {
      event.respondWith(caches.match(req).then((hit) => hit || fetch(req)))
    }
    return
  }
  event.respondWith(caches.open(key).then(async (cache) => (await cache.match(url)) || fetch(req)))
})
