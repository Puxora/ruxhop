const CHANNEL_LABEL = 'ruxhop-file'
const END_OF_FILE = 'end'
const ACK_PREFIX = 'ack:'
const GATHER_TIMEOUT = 1200
const CONNECT_TIMEOUT = 2000
const CONTROL_STOP_TIMEOUT = 2500
const SEND_BUFFER_LOW_WATER = 128 * 1024

type FileFrame = Uint8Array | number

function frameSize(frame: FileFrame) {
  return typeof frame === 'number' ? 8 : frame.length
}

function gatherCandidates(peer: RTCPeerConnection) {
  if (peer.iceGatheringState === 'complete') return Promise.resolve()
  return new Promise<void>((resolve) => {
    const done = () => {
      window.clearTimeout(timer)
      peer.removeEventListener('icegatheringstatechange', changed)
      resolve()
    }
    const changed = () => {
      if (peer.iceGatheringState === 'complete') done()
    }
    const timer = window.setTimeout(done, GATHER_TIMEOUT)
    peer.addEventListener('icegatheringstatechange', changed)
  })
}

export function createDirectFileChannel(
  offer: string | null,
  receiveWindow: number,
  frameBytes: number,
) {
  let peer: RTCPeerConnection
  try {
    // Host candidates can establish a direct route. Iroh remains the relay fallback.
    peer = new RTCPeerConnection({ iceServers: [] })
  } catch {
    return null
  }

  let channel: RTCDataChannel | undefined
  let closed = false
  let ended = false
  const queue: FileFrame[] = []
  const queueLimit = Math.max(64, Math.ceil(receiveWindow / frameBytes))
  let queuedBytes = 0
  let reader: {
    resolve: (data: FileFrame | null) => void
    reject: (error: string) => void
  } | undefined
  let writer: { resolve: () => void; reject: (error: string) => void } | undefined
  let notifyOpened: (opened: boolean) => void = () => {}
  const opened = new Promise<boolean>((resolve) => {
    notifyOpened = resolve
  })

  function close() {
    if (closed) return
    closed = true
    notifyOpened(false)
    reader?.reject('offline')
    reader = undefined
    writer?.reject('offline')
    writer = undefined
    queue.length = 0
    queuedBytes = 0
    peer.close()
  }

  function attach(dataChannel: RTCDataChannel) {
    if (closed || channel || dataChannel.label !== CHANNEL_LABEL) {
      dataChannel.close()
      return
    }
    channel = dataChannel
    channel.binaryType = 'arraybuffer'
    channel.bufferedAmountLowThreshold = SEND_BUFFER_LOW_WATER
    channel.onbufferedamountlow = () => {
      writer?.resolve()
      writer = undefined
    }
    channel.onopen = () => notifyOpened(true)
    channel.onclose = close
    channel.onerror = close
    if (channel.readyState === 'open') notifyOpened(true)
    channel.onmessage = ({ data }) => {
      if (closed) return
      if (ended) {
        close()
        return
      }
      if (data === END_OF_FILE) {
        ended = true
        reader?.resolve(null)
        reader = undefined
        return
      }
      const frame = data instanceof ArrayBuffer
        ? new Uint8Array(data)
        : typeof data === 'string' && data.startsWith(ACK_PREFIX)
          ? Number(data.slice(ACK_PREFIX.length))
          : NaN
      if (
        (typeof frame === 'number' ? !Number.isSafeInteger(frame) || frame <= 0 : !frame.length) ||
        queuedBytes + frameSize(frame) > receiveWindow ||
        queue.length >= queueLimit
      ) {
        close()
        return
      }
      if (reader) {
        reader.resolve(frame)
        reader = undefined
      } else {
        queue.push(frame)
        queuedBytes += frameSize(frame)
      }
    }
  }

  peer.onconnectionstatechange = () => {
    if (peer.connectionState === 'failed' || peer.connectionState === 'closed') close()
  }
  peer.ondatachannel = ({ channel: incoming }) => attach(incoming)

  async function prepare() {
    try {
      if (offer) {
        await peer.setRemoteDescription({ type: 'offer', sdp: offer })
        await peer.setLocalDescription(await peer.createAnswer())
      } else {
        attach(peer.createDataChannel(CHANNEL_LABEL))
        await peer.setLocalDescription(await peer.createOffer())
      }
      await gatherCandidates(peer)
      const sdp = peer.localDescription?.sdp
      return !closed && sdp?.includes('a=candidate:') ? sdp : null
    } catch {
      return null
    }
  }

  async function connect(answer: string | null) {
    let timer: number | undefined
    try {
      const ready = async () => {
        if (answer) await peer.setRemoteDescription({ type: 'answer', sdp: answer })
        return opened
      }
      const timeout = new Promise<false>((resolve) => {
        timer = window.setTimeout(() => resolve(false), CONNECT_TIMEOUT)
      })
      return (await Promise.race([ready(), timeout])) && channel?.readyState === 'open'
    } catch {
      return false
    } finally {
      window.clearTimeout(timer)
    }
  }

  function read(): Promise<FileFrame | null> {
    const frame = queue.shift()
    if (frame !== undefined) {
      queuedBytes -= frameSize(frame)
      return Promise.resolve(frame)
    }
    if (closed || reader) return Promise.reject('offline')
    if (ended) return Promise.resolve(null)
    return new Promise((resolve, reject) => {
      reader = { resolve, reject }
    })
  }

  function openChannel() {
    if (channel?.readyState !== 'open') throw 'offline'
    return channel
  }

  function waitForSend() {
    if (openChannel().bufferedAmount <= SEND_BUFFER_LOW_WATER) return
    return new Promise<void>((resolve, reject) => {
      writer = { resolve, reject }
    })
  }

  return {
    prepare,
    connect,
    read,
    waitForSend,
    send: (bytes: Uint8Array<ArrayBuffer>) => {
      const active = openChannel()
      for (let offset = 0; offset < bytes.length; offset += frameBytes) {
        active.send(bytes.subarray(offset, offset + frameBytes))
      }
    },
    acknowledge: (done: number) => openChannel().send(ACK_PREFIX + done),
    finish: () => openChannel().send(END_OF_FILE),
    waitForControl: () => new Promise<void>((resolve) => window.setTimeout(resolve, CONTROL_STOP_TIMEOUT)),
    close,
  }
}
