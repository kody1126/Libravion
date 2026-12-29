import test from 'node:test'
import assert from 'node:assert/strict'
import { ACCOUNT_AGENT_FACTS, buildAccountRows, authAgentKeyFor } from '../src/agentAccountModel.ts'
import { buildCursorManifest, previewHostFor } from '../src/agentCapability.ts'
import { QUOTA_AGENTS, previewQuota } from '../src/quotaModel.ts'

test('five product rows reuse cursor-agent only, without deriving a Grok account', () => {
  const names = ['Codex', 'DeepSeek Harness', 'Antigravity', 'MiniMax Code', 'Grok Build']
  assert.deepEqual(ACCOUNT_AGENT_FACTS.map(f => f.displayName), names)
  assert.deepEqual(buildAccountRows({ snapshot:null, preview:null, nowMs:0 }).map(f=>f.displayName), names)
  assert.equal(authAgentKeyFor('cursor'), 'cursor-agent')
  assert.equal(previewHostFor('cursor-agent'), 'cursor-agent')
  assert.equal(buildCursorManifest({ state:undefined, catalog:null }).displayName, 'Grok Build')
  assert.equal(QUOTA_AGENTS.length, 5)
  assert.deepEqual(QUOTA_AGENTS.filter(f=>f.name==='Grok Build').map(f=>f.id), ['cursor-agent'])
  const state = { connected:true, blocked:false, safeToStart:true, install:{available:true, cliKind:'cursor-agent', verifiedProduct:'cursor-agent'} }
  const host = { noProviderMode:false, previewSnapshot:{agents:{'cursor-agent':state},sessions:[]}, manifests:[] }
  const view = previewQuota('cursor-agent',host,null,0)
  assert.equal(view.connection,'已连接')
  assert.equal(view.allowed,null)
  assert.equal(view.receipt,null)
  assert.match(view.source,/Cursor/)
  assert.doesNotMatch(view.source,/Grok/)
})
