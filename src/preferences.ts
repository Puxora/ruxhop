// A PWA upgrade can reuse an origin that already has unrelated storage keys.
export const preferences = {
  language: 'ruxhop:language',
  theme: 'ruxhop:theme',
  deviceName: 'ruxhop:webDeviceName',
  autoReceive: 'ruxhop:autoReceive',
  centerUrl: 'ruxhop:centerUrl',
  serviceMode: 'ruxhop:serviceMode',
} as const
