import { shallowRef } from 'vue'
import type { ConnectionInvite } from '../account'
import { centerUnavailable, now, post, type Signer } from './sessionRequests'

export interface ConnectionRequest {
  request: string
  name: string
  kind: string
  verify: string
}

type ConnectionStart =
  | { guest?: true; peer?: true; ticket: string }
  | { request: string; verify: string; expires: number }

const WAIT_MS = 1000
const AUTHORIZATION_REQUEST_MS = 20_000
const remainingMs = (expires: number) => Math.max(0, expires * 1000 - Date.now())

export async function joinConnection<T>(
  signer: Signer,
  params: object,
  onVerify?: (code: string) => void,
  active: () => boolean = () => true,
): Promise<T | string> {
  const start = () => post<ConnectionStart>(
    signer, '/v1/connection/request', params, undefined, AUTHORIZATION_REQUEST_MS,
  )
  let started: ConnectionStart
  try {
    started = await start()
  } catch (error) {
    if (!active() || !centerUnavailable(error)) throw error
    started = await start()
  }
  if (!active()) throw 'cancelled'
  if ('ticket' in started) return started.ticket
  onVerify?.(started.verify)
  const end = Math.min(started.expires + 3, now() + 123)
  while (active()) {
    const timeout = Math.min(AUTHORIZATION_REQUEST_MS, remainingMs(end))
    if (!timeout) throw 'expired'
    try {
      const result = await post<T | { pending: true }>(signer, '/v1/connection/get', {
        request: started.request,
      }, undefined, timeout)
      if (!active()) throw 'cancelled'
      if (result && typeof result === 'object' && !('pending' in result)) return result
    } catch (error) {
      if (!centerUnavailable(error)) throw error
    }
    const remaining = remainingMs(end)
    if (!remaining) throw 'expired'
    await new Promise<void>(resolve => window.setTimeout(resolve, Math.min(WAIT_MS, remaining)))
  }
  throw 'cancelled'
}

export function useConnectionInvites(
  current: () => { signer: Signer; registration: string } | undefined,
  sync: () => Promise<void>,
) {
  const pending = shallowRef<ConnectionRequest>()
  let timer: number | undefined
  let revision = 0
  let issuing: Promise<ConnectionInvite> | undefined
  let creation: AbortController | undefined
  let active: ConnectionInvite | undefined
  let answering = false

  function clear() {
    revision++
    creation?.abort()
    creation = undefined
    issuing = undefined
    clearTimeout(timer)
    active = undefined
    pending.value = undefined
  }

  function poll(invite: ConnectionInvite, generation: number) {
    if (revision !== generation) return
    const remaining = remainingMs(invite.expires)
    if (!remaining) {
      clear()
      return
    }
    timer = window.setTimeout(async () => {
      const session = current()
      if (revision !== generation || !session) return
      const timeout = Math.min(AUTHORIZATION_REQUEST_MS, remainingMs(invite.expires))
      if (!timeout) {
        clear()
        return
      }
      try {
        const result = await post<{ requests: ConnectionRequest[] }>(
          session.signer, '/v1/connection/pending/get',
          { registration: session.registration, code: invite.code }, undefined, timeout,
        )
        if (revision !== generation) return
        if (!answering) pending.value = result.requests[0]
      } catch (error) {
        if (revision !== generation) return
        if (error === 'invite' || error === 'removed') {
          clear()
          return
        }
      }
      poll(invite, generation)
    }, Math.min(WAIT_MS, remaining))
  }

  function issue() {
    const session = current()
    if (!session) return Promise.reject('removed')
    if (issuing) return issuing
    if (pending.value) return Promise.reject('busy')
    clear()
    const generation = revision
    creation = new AbortController()
    issuing = post<ConnectionInvite>(
      session.signer, '/v1/connection/create', { registration: session.registration },
      creation, AUTHORIZATION_REQUEST_MS,
    ).then(invite => {
      if (revision !== generation || current()?.registration !== session.registration) throw 'removed'
      if (!/^[0-9]{9}$/.test(invite.code) || invite.expires <= now()) throw 'invalid'
      active = invite
      poll(invite, generation)
      return invite
    }).finally(() => {
      if (generation === revision) {
        issuing = undefined
        creation = undefined
      }
    })
    return issuing
  }

  async function answer(accept: boolean) {
    const request = pending.value
    const session = current()
    if (!request || !session || !active || answering) return
    answering = true
    try {
      await post(session.signer, '/v1/connection/answer', {
        registration: session.registration, request: request.request, accept,
      }, undefined, AUTHORIZATION_REQUEST_MS)
      pending.value = undefined
      if (accept) {
        clear()
        await sync()
      }
    } finally {
      answering = false
    }
  }

  return { pending, issue, answer, clear }
}
