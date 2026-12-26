const databaseName = 'tahtapilot'
const storeName = 'keys'
const deviceName = 'device'

function openKeys(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(databaseName, 1)
    request.onupgradeneeded = () => {
      request.result.createObjectStore(storeName)
    }
    request.onerror = () => reject(request.error)
    request.onsuccess = () => resolve(request.result)
  })
}

function readPair(db: IDBDatabase): Promise<CryptoKeyPair | undefined> {
  return new Promise((resolve, reject) => {
    const request = db.transaction(storeName, 'readonly').objectStore(storeName).get(deviceName)
    request.onerror = () => reject(request.error)
    request.onsuccess = () => resolve(request.result as CryptoKeyPair | undefined)
  })
}

function writePair(db: IDBDatabase, keys: CryptoKeyPair): Promise<void> {
  return new Promise((resolve, reject) => {
    const transaction = db.transaction(storeName, 'readwrite')
    transaction.objectStore(storeName).put(keys, deviceName)
    // Also after an error; a full disk is told by `abort` alone.
    transaction.onabort = () => reject(transaction.error)
    transaction.oncomplete = () => resolve()
  })
}

export async function deviceKey(): Promise<CryptoKeyPair> {
  const db = await openKeys()
  try {
    const existing = await readPair(db)
    if (existing) return existing
    const keys = await crypto.subtle.generateKey(
      { name: 'ECDSA', namedCurve: 'P-256' },
      false,
      ['sign', 'verify'],
    )
    try {
      await navigator.storage?.persist?.()
    } catch {
      // Persist is a best-effort request, not a pairing prerequisite.
    }
    await writePair(db, keys)
    return keys
  } finally {
    db.close()
  }
}

function base64url(data: ArrayBuffer): string {
  const bytes = new Uint8Array(data)
  let binary = ''
  for (const byte of bytes) binary += String.fromCharCode(byte)
  return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '')
}

export async function publicKeyBase64(keys: CryptoKeyPair): Promise<string> {
  const raw = await crypto.subtle.exportKey('raw', keys.publicKey)
  return base64url(raw)
}

export async function signChallenge(keys: CryptoKeyPair, nonce: string): Promise<string> {
  const message = new TextEncoder().encode('tahtapilot-controller-v1\n' + nonce)
  const signature = await crypto.subtle.sign(
    { name: 'ECDSA', hash: 'SHA-256' },
    keys.privateKey,
    message,
  )
  return base64url(signature)
}
