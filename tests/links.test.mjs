import { test } from 'node:test'
import assert from 'node:assert/strict'
import { linkLabel, traversalStatus } from '../src/utils/links.ts'

test('an open standby relay alone does not identify the selected path or NAT traversal', () => {
  const direct = { label: 'direct', route: 'direct', switched: false, relayTx: 64, directTx: 2048 }
  assert.equal(traversalStatus(direct), 'directObserved')
  assert.equal(traversalStatus({ ...direct, switched: true }), 'relayToDirect')
  const upgraded = { ...direct, switched: true, traversal: true }
  assert.equal(traversalStatus(upgraded), 'traversalDirect')
  assert.equal(traversalStatus({ ...upgraded, partial: true }), 'relayToDirect')
  assert.equal(traversalStatus({ ...upgraded, label: 'lan' }), 'noTraversalNeeded')
  assert.equal(traversalStatus({ ...upgraded, label: 'virtualDirect' }), 'noTraversalNeeded')
  assert.equal(traversalStatus({ ...upgraded, route: 'relay', label: 'privateRelay' }), 'relayActive')
  assert.equal(traversalStatus({ label: 'detecting', route: null }), 'detecting')
})

test('missing path evidence and measured latency stay separate', () => {
  const t = (key, args) => args ? [key,args.name,args.ms].join('/') : key
  assert.equal(linkLabel({ label: 'detecting' }, t), 'detecting')
  assert.equal(linkLabel({ label: 'privateRelay', rttMs: 27 }, t), 'linkLatency/privateRelay/27')
})
