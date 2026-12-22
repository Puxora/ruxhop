export type Signer = { id: string; sign(path: string, body: string): string }

const REGISTRATION = '/v1/auth/registration/get'
const REDEEM = '/v1/auth/redeem'
const REMOVE = '/v1/device/remove'
const LIST = '/v1/device/list'
const errors: Record<number, string> = {
  401: 'credentials',
  403: 'removed',
  408: 'clock',
  409: 'conflict',
  429: 'rate',
  422: 'invalid',
}

export const now = () => Math.floor(Date.now() / 1000)
export const centerUnavailable = (error: unknown) => error === 'centerOffline' || error === 'centerTimeout'

export async function post<T>(
  signer: Signer,
  path: string,
  params: object,
  controller = new AbortController(),
  deadline = 12_000,
): Promise<T> {
  const nonce = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')
  const body = JSON.stringify({ ...params, time: now(), nonce })
  const packet = { id: signer.id, body, signature: signer.sign(path, body) }
  let timedOut = false
  const timeout = window.setTimeout(() => {
    timedOut = true
    controller.abort()
  }, deadline)
  try {
    const response = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(packet),
      cache: 'no-store',
      credentials: 'omit',
      redirect: 'error',
      signal: controller.signal,
    })
    if (response.status === 504) throw 'centerTimeout'
    if (path === REGISTRATION && (response.status === 404 || response.status === 405)) throw 'unsupported'
    const data = await response.json()
    if (response.ok && data.code === 0) return data.data as T
    if (response.status === data.code) {
      const reason = data.data?.reason
      if (path.startsWith('/v1/connection/') && (reason === 'invite' || reason === 'denied')) throw reason
      throw errors[data.code] || 'centerOffline'
    }
    throw 'centerOffline'
  } catch (error) {
    if (typeof error === 'string') throw error
    throw timedOut ? 'centerTimeout' : 'centerOffline'
  } finally {
    clearTimeout(timeout)
  }
}

async function receipt<T extends { registration: string }>(signer: Signer, token: string) {
  try {
    const data = await post<T | { pending: true }>(signer, REGISTRATION, { token }, undefined, 2_000)
    if (data && 'pending' in data && data.pending === true) return 'unused' as const
    if (data && 'registration' in data && typeof data.registration === 'string') return data
  } catch (error) {
    if (error === 'removed' || error === 'credentials') throw 'credentials'
    if (error === 'unsupported') return 'unsupported' as const
  }
  throw 'registrationPending'
}

export async function redeemRegistration<T extends { registration: string }>(
  signer: Signer,
  params: { token: string },
  recovering: boolean,
): Promise<T> {
  if (recovering) {
    const previous = await receipt<T>(signer, params.token)
    if (previous === 'unsupported') throw 'centerTimeout'
    if (previous !== 'unused') return previous
  }
  try {
    return await post<T>(signer, REDEEM, params)
  } catch (error) {
    if (!centerUnavailable(error) && error !== 'credentials') throw error
    const result = await receipt<T>(signer, params.token)
    if (result === 'unsupported' || (result === 'unused' && error === 'credentials')) throw error
    if (result === 'unused') throw 'registrationPending'
    return result
  }
}

async function checkRemoval(signer: Signer, registration: string, controller: AbortController) {
  if (controller.signal.aborted) return 'unknown'
  try {
    const current = await post<{ registration: string }>(signer, LIST, { registration }, controller, 1_300)
    return current?.registration === registration ? 'active' : 'unknown'
  } catch (error) {
    return error === 'removed' ? 'removed' : 'unknown'
  }
}

export async function removeRegistration(signer: Signer, registration: string) {
  const removal = { registration, target: signer.id }
  const request = new AbortController()
  const verification = new AbortController()
  let beginCheck!: () => void
  let checkTimer = 0
  const delay = new Promise<void>(resolve => {
    beginCheck = resolve
    checkTimer = window.setTimeout(resolve, 700)
  })
  const confirmed = delay.then(() => checkRemoval(signer, registration, verification))
  const submit = (controller: AbortController | undefined, deadline: number) =>
    post(signer, REMOVE, removal, controller, deadline).catch(error => {
      if (error !== 'removed') throw error
    })

  try {
    const original = submit(request, 3_500)
    try {
      await Promise.race([original, confirmed.then(status => status === 'removed' ? undefined : original)])
    } catch (error) {
      if (!centerUnavailable(error)) throw error
      beginCheck()
      const status = await confirmed
      if (status === 'removed') return
      if (status !== 'active') throw 'centerTimeout'
      // The original registration anchors both attempts, even if another login commits in between.
      await submit(undefined, 1_200)
    }
  } finally {
    clearTimeout(checkTimer)
    request.abort()
    verification.abort()
    beginCheck()
  }
}
