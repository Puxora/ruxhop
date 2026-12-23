type Translate = (key: string, values: Record<string, string>) => string

export function notificationLabels(t: Translate) {
  const sender = '{sender}'
  const size = '{size}'
  return {
    notifyIncomingRequest: t('tray.notifyIncomingRequest', { sender, file: '{file}' }),
    notifyJoinRequest: t('tray.notifyJoinRequest', { sender }),
    notifyFileReceived: t('tray.notifyFileReceived', { name: '{name}', size }),
    notifyFilesReceived: t('tray.notifyFilesReceived', { count: '{count}', size }),
  }
}
