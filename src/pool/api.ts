export async function request<T>(path: string, data?: object, token?: string): Promise<T> {
  const headers = new Headers()
  if (data) headers.set('Content-Type', 'application/json')
  if (token) headers.set('Authorization', 'Bearer ' + token)
  const response = await fetch('/v1/' + path, {
    method: data ? 'POST' : 'GET',
    body: data ? JSON.stringify(data) : undefined,
    headers,
    cache: 'no-store',
    redirect: 'error',
    signal: AbortSignal.timeout(10000),
  })
  if (!response.ok) throw response.status
  const result = await response.json()
  if (result.code !== 0) throw result.code
  return result.data as T
}
