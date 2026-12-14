// Store the private seed and roster together. The wrapping key cannot be exported.
interface Stored {
  key: CryptoKey
  iv: Uint8Array<ArrayBuffer>
  cipher: ArrayBuffer
}
async function record(action: 'load' | 'save' | 'clear', value?: Stored) {
  const db = await new Promise<IDBDatabase>((resolve, reject) => {
    const open = indexedDB.open('relayleaf-device', 1)
    open.onupgradeneeded = () => open.result.createObjectStore('device')
    open.onsuccess = () => resolve(open.result)
    open.onerror = () => reject('save')
  })
  try {
    return await new Promise<Stored | undefined>((resolve, reject) => {
      const transaction = db.transaction('device', action === 'load' ? 'readonly' : 'readwrite')
      const store = transaction.objectStore('device')
      const request =
        action === 'load'
          ? store.get('active')
          : action === 'save'
            ? store.put(value, 'active')
            : store.delete('active')
      transaction.oncomplete = () => resolve(action === 'load' ? request.result : undefined)
      transaction.onabort = () => reject('save')
    })
  } finally {
    db.close()
  }
}
export async function readIdentity<T>() {
  const stored = await record('load')
  if (!stored) return
  const bytes = await crypto.subtle.decrypt(
    { name: 'AES-GCM', iv: stored.iv },
    stored.key,
    stored.cipher,
  )
  const data = JSON.parse(new TextDecoder().decode(bytes))
  return { seed: new Uint8Array(data.seed), directory: data.directory as T, key: stored.key }
}
export async function saveIdentity(seed: Uint8Array, directory: object, key: CryptoKey) {
  const iv = crypto.getRandomValues(new Uint8Array(12))
  const bytes = new TextEncoder().encode(JSON.stringify({ seed: Array.from(seed), directory }))
  const cipher = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, bytes)
  await record('save', { key, iv, cipher })
}
export const forgetIdentity = () => record('clear')
