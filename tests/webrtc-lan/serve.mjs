import { spawnSync } from 'node:child_process'
import { randomInt, randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { networkInterfaces } from 'node:os'
import { parseArgs } from 'node:util'

const ROOM_TIMEOUT_MS = 15 * 60 * 1000
const MAX_ROOMS = 32
const MAX_SIGNAL_BYTES = 64 * 1024
const ROOM_CODE = /^[1-9]\d{5}$/
const VIRTUAL_INTERFACE = /vethernet|tailscale|wintun|wireguard|virtualbox|vmware|docker|zerotier|loopback/i

function windowsLanConfiguration() {
  const query = [
    '[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)',
    "$ErrorActionPreference = 'Stop'",
    '$result = @(foreach ($config in Get-NetIPConfiguration) {',
    "  if (!$config.NetAdapter.HardwareInterface -or $config.NetAdapter.Status -ne 'Up') { continue }",
    '  foreach ($ip in @($config.IPv4Address)) {',
    "    if ($ip.AddressState -ne 'Preferred' -or $ip.SkipAsSource) { continue }",
    '    [pscustomobject]@{ address = $ip.IPAddress; hasGateway = [bool]$config.IPv4DefaultGateway }',
    '  }',
    '})',
    'ConvertTo-Json -InputObject $result -Compress',
  ].join('\n')
  const probe = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', query], {
    encoding: 'utf8', timeout: 15000, windowsHide: true,
  })
  if (probe.status !== 0) return []
  try {
    const result = JSON.parse(probe.stdout)
    return Array.isArray(result) ? result : []
  } catch {
    return []
  }
}

function selectLanInterface(candidates, windowsConfiguration) {
  if (windowsConfiguration === null) {
    return candidates.find(({ name }) => !VIRTUAL_INTERFACE.test(name)) ?? candidates[0]
  }
  const physicalAddresses = new Map(windowsConfiguration.map(({ address, hasGateway }) => [address, hasGateway]))
  const physical = candidates.filter(({ address }) => physicalAddresses.has(address))
  const routed = physical.filter(({ address }) => physicalAddresses.get(address))
  const preferred = routed.length ? routed : physical
  return preferred.length === 1 ? preferred[0] : undefined
}

const { values: options } = parseArgs({
  options: {
    host: { type: 'string' },
    port: { type: 'string', default: '8787' },
  },
})

const interfaces = Object.entries(networkInterfaces()).flatMap(([name, addresses]) =>
  (addresses ?? []).filter(address => address.family === 'IPv4').map(address => ({ ...address, name })),
)
const lanInterfaces = interfaces.filter(({ address, internal }) =>
  !internal && /^(10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[0-1])\.|169\.254\.)/.test(address),
)
const windowsConfiguration = !options.host && process.platform === 'win32' ? windowsLanConfiguration() : null
const selectedInterface = options.host
  ? interfaces.find(({ address }) => address === options.host)
  : selectLanInterface(lanInterfaces, windowsConfiguration)
const host = options.host ?? selectedInterface?.address
const port = Number(options.port)

if (!host || (host !== '127.0.0.1' && !lanInterfaces.some(({ address }) => address === host))) {
  console.error('Specify the IPv4 address of your Wi-Fi or Ethernet adapter with --host. Available addresses: ' +
    lanInterfaces.map(({ address, name }) => address + ' (' + name + ')').join(', '))
  process.exit(1)
}
if (!/^\d+$/.test(options.port) || !Number.isInteger(port) || port > 65535) {
  console.error('Use --port with a port number from 0 to 65535.')
  process.exit(1)
}

const html = await readFile(new URL('./index.html', import.meta.url))
const rooms = new Map()

class SignalError extends Error {
  constructor(status, key) {
    super(key)
    this.status = status
  }
}

function reply(response, status, payload) {
  response.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' })
  response.end(JSON.stringify(payload))
}

async function readMessage(request) {
  if (request.headers['content-type']?.split(';', 1)[0] !== 'application/json') {
    throw new SignalError(415, 'requestInvalid')
  }
  if (Number(request.headers['content-length']) > MAX_SIGNAL_BYTES) {
    throw new SignalError(413, 'requestInvalid')
  }
  const chunks = []
  let received = 0
  for await (const chunk of request.iterator({ destroyOnReturn: false })) {
    received += chunk.length
    if (received > MAX_SIGNAL_BYTES) {
      request.resume()
      throw new SignalError(413, 'requestInvalid')
    }
    chunks.push(chunk)
  }
  let message
  try {
    message = JSON.parse(Buffer.concat(chunks).toString('utf8'))
  } catch {
    throw new SignalError(400, 'requestInvalid')
  }
  if (!message || typeof message !== 'object' || Array.isArray(message)) {
    throw new SignalError(400, 'requestInvalid')
  }
  return message
}

function signal(message) {
  const now = Date.now()
  for (const [code, room] of rooms) {
    if (room.expiresAt <= now) rooms.delete(code)
  }

  const { action, code, token, sdp } = message
  if (action === 'create') {
    if (rooms.size >= MAX_ROOMS) throw new SignalError(503, 'serverBusy')
    let newCode = String(randomInt(100000, 1000000))
    while (rooms.has(newCode)) newCode = String(randomInt(100000, 1000000))
    const hostToken = randomUUID()
    rooms.set(newCode, {
      hostToken, guestToken: null, offer: null, answer: null, expiresAt: now + ROOM_TIMEOUT_MS,
    })
    return { code: newCode, token: hostToken, role: 'host' }
  }

  const room = typeof code === 'string' && ROOM_CODE.test(code) ? rooms.get(code) : undefined
  if (!room) throw new SignalError(404, 'roomMissing')
  if (action === 'join') {
    if (room.guestToken) throw new SignalError(409, 'roomFull')
    room.guestToken = randomUUID()
    room.expiresAt = now + ROOM_TIMEOUT_MS
    return { code, token: room.guestToken, role: 'guest' }
  }

  if (typeof token !== 'string' || (token !== room.hostToken && token !== room.guestToken)) {
    throw new SignalError(403, 'roomInvalid')
  }
  room.expiresAt = now + ROOM_TIMEOUT_MS
  if (action === 'state') return { paired: !!room.guestToken, offer: room.offer, answer: room.answer }
  if (action === 'leave') {
    rooms.delete(code)
    return {}
  }

  const field = token === room.hostToken ? 'offer' : 'answer'
  if (action !== field || typeof sdp !== 'string' || !sdp.startsWith('v=0') || sdp.length > 16 * 1024) {
    throw new SignalError(400, 'requestInvalid')
  }
  if (!room.guestToken || (field === 'answer' && !room.offer) || (room[field] && room[field] !== sdp)) {
    throw new SignalError(409, 'peerError')
  }
  room[field] = sdp
  return {}
}

const server = createServer(async (request, response) => {
  response.setHeader('Cache-Control', 'no-store')
  response.setHeader('X-Content-Type-Options', 'nosniff')
  const authority = host + ':' + server.address().port
  const fromThisHost = request.headers.host === authority
  const origin = request.headers.origin
  const sameOrigin = origin === undefined || origin === 'http://' + authority
  try {
    if (!fromThisHost || !sameOrigin) throw new SignalError(403, 'requestInvalid')
    if (request.method === 'GET' && request.url === '/') {
      response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
      response.end(html)
      return
    }
    if (request.method === 'GET' && request.url === '/favicon.ico') {
      response.writeHead(204).end()
      return
    }
    if (request.method === 'POST' && request.url === '/signal') {
      reply(response, 200, signal(await readMessage(request)))
      return
    }
    reply(response, 404, { error: 'requestInvalid' })
  } catch (error) {
    if (response.destroyed) return
    if (error instanceof SignalError) reply(response, error.status, { error: error.message })
    else reply(response, 500, { error: 'serverError' })
  }
})

server.on('error', error => {
  console.error('Unable to start the LAN test: ' + error.message)
  process.exitCode = 1
})
server.listen(port, host, () => {
  if (selectedInterface) console.log('Interface: ' + selectedInterface.name)
  console.log('http://' + host + ':' + server.address().port + '/')
})
