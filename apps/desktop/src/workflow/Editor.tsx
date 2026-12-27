import { useRef, useState } from 'react'
import type { Definition, Flow, NodeKind, NodeSpec, Proposal, Ref } from './contract'
import * as host from './host'
import { issue, kinds, layers, limits, lines, linkHint, newNode, policyFields } from './model'
import { AgentSelect, NodePicker, TextField } from './Parts'

export type Draft = Proposal & { prior: Ref | null }

type EditorProps = {
  projectId: number
  draft: Draft
  onSaved: (flow: Flow) => void
  onCancel: () => void
}

function NodeEditor({ nodes, node, update, remove }: {
  nodes: NodeSpec[]
  node: NodeSpec
  update: (changes: Partial<NodeSpec>) => void
  remove: () => void
}) {
  const [confirm, setConfirm] = useState(false)
  const requires = nodes.filter(item => item.dependsOn.includes(node.id))
  function kindChanged(kind: NodeKind) {
    update({ kind, agent: null })
  }

  return <section className="lr-detail wf-stack" aria-label="编辑节点">
    <div className="wf-line">
      <strong>节点 {nodes.indexOf(node) + 1}</strong>
      <button type="button" className="wf-danger" disabled={nodes.length < 2}
        onClick={() => setConfirm(true)}>移除节点</button>
    </div>
    {confirm && <div className="wf-note wf-stack">
      <span>移除此节点{requires.length ? '将同时解除以下节点对它的依赖。' + requires.map(n => n.title || n.id).join('、') : '？'}</span>
      <div className="lr-toolbar">
        <button type="button" onClick={() => setConfirm(false)}>保留节点</button>
        <button type="button" className="wf-danger" onClick={remove}>确认移除</button>
      </div>
    </div>}
    <TextField label="节点标题" limit={limits.name} value={node.title} onChange={title => update({ title })} />
    <div className="wf-fields">
      <label>节点类型
        <select value={node.kind} onChange={e => kindChanged(e.target.value as NodeKind)}>
          {Object.entries(kinds).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
        </select>
      </label>
      <label>优先级
        <select value={node.priority} onChange={e => update({ priority: Number(e.target.value) })}>
          {Array.from({ length: 10 }, (_, n) => <option key={n} value={n}>{n}{n === 9 ? ' · 最高' : n === 0 ? ' · 最低' : ''}</option>)}
        </select>
      </label>
      {node.kind === 'agent' && <AgentSelect value={node.agent} onChange={agent => update({ agent })} />}
    </div>
    {node.kind === 'checkpoint' && <small>启动后自动汇总当前项目的匿名计数，不调用模型。</small>}
    {node.kind === 'approval' && <small>由本人复核上游成果并批准或说明拒绝原因。</small>}
    {node.kind === 'agent' && <small>指派后仍须选择本项目会话、预览并确认发送。可用性以实际连接为准。</small>}
    {nodes.length > 1 && <fieldset className="wf-deps">
      <legend>等待哪些节点完成</legend>
      <div className="lr-toolbar">
        {nodes.map((item, index) => {
          if (item.id === node.id) return null
          const checked = node.dependsOn.includes(item.id)
          const dependsOn = checked ? node.dependsOn.filter(id => id !== item.id) : [...node.dependsOn, item.id]
          const cyclic = !checked && !layers(nodes.map(n => n === node ? { ...node, dependsOn } : n))
          return <label key={item.id} className="wf-check">
            <input type="checkbox" checked={checked} disabled={cyclic} onChange={() => update({ dependsOn })} />
            {index + 1}. {item.title || '未命名节点'}{cyclic && '（会形成循环）'}
          </label>
        })}
      </div>
      <small>不选表示无前置依赖。同层节点能否并行由实际运行限制决定。</small>
    </fieldset>}
    <TextField label="节点目标" rows={2} limit={limits.goal} value={node.goal} onChange={goal => update({ goal })} />
    <TextField label="验收标准" rows={2} limit={limits.acceptance} value={node.acceptance}
      onChange={acceptance => update({ acceptance })} />
    <TextField label="节点上下文（可选）" rows={3} limit={limits.context} value={node.context}
      onChange={context => update({ context })} hint="只填写本节点需要的背景，不要包含凭据。" />
    <TextField label="工程引用（可选）" rows={2} value={node.links.join('\n')} hint={linkHint}
      onChange={text => update({ links: text.split('\n') })} />
  </section>
}

export function Editor({ projectId, draft, onSaved, onCancel }: EditorProps) {
  const [def, setDef] = useState(draft.definition)
  const [selected, setSelected] = useState(def.nodes[0]!.id)
  const [discard, setDiscard] = useState(false)
  const [error, setError] = useState('')
  const [saving, setSaving] = useState(false)
  const lock = useRef(false)
  const { nodes, policy } = def
  const active = nodes.find(node => node.id === selected)!
  const validation = issue(def)
  const agents = nodes.filter(node => node.kind === 'agent').length

  function patch(changes: Partial<Definition>) {
    setDef({ ...def, ...changes })
    setDiscard(false)
    setError('')
  }

  function add() {
    const node = newNode(nodes, selected)
    patch({ nodes: [...nodes, node] })
    setSelected(node.id)
  }

  function remove() {
    const next = nodes.filter(node => node.id !== selected).map(node =>
      ({ ...node, dependsOn: node.dependsOn.filter(id => id !== selected) }))
    patch({ nodes: next })
    setSelected(next[0]!.id)
  }

  async function save() {
    if (validation || lock.current) return
    lock.current = true
    setSaving(true)
    setError('')
    const definition = {
      ...def, name: def.name.trim(), goal: def.goal.trim(),
      nodes: nodes.map(node => ({ ...node, title: node.title.trim(), links: lines(node.links) })),
    }
    try {
      onSaved(await host.save(projectId, draft.prior, definition))
    } catch (e) {
      setError(host.problem(e, '未能确认保存结果。请返回列表核对，避免重复创建。'))
    } finally {
      lock.current = false
      setSaving(false)
    }
  }

  return <div className="wf-stack">
    <div className="lr-page-head wf-line">
      <strong>{draft.prior ? '编辑草稿 · 版本 ' + draft.prior.revision : '新建工作流'}</strong>
      <button type="button" disabled={saving} onClick={() => def === draft.definition ? onCancel() : setDiscard(true)}>取消编辑</button>
    </div>
    {discard && <div className="wf-note wf-line">
      <span>放弃未保存的修改？</span>
      <div className="lr-toolbar">
        <button type="button" onClick={() => setDiscard(false)}>继续编辑</button>
        <button type="button" className="wf-danger" disabled={saving} onClick={onCancel}>放弃修改</button>
      </div>
    </div>}
    {draft.reasons.length > 0 && <div className="wf-note">
      <strong>初始建议</strong>
      {draft.reasons.map((item, i) => <p key={i}>{item}</p>)}
    </div>}
    <fieldset className="wf-stack" disabled={saving}>
      <TextField label="工作流名称" value={def.name} limit={limits.name} onChange={name => patch({ name })} />
      <TextField label="工作流目标" rows={2} value={def.goal} limit={limits.goal} onChange={goal => patch({ goal })} />
      <section className="lr-card wf-stack" aria-label="权限与预算">
        <strong>权限与预算</strong>
        <div className="wf-fields">
          {policyFields.map(([key, label, min, max]) => <label key={key}>{label}
            <input type="number" min={min} max={max} step={1} value={Number.isFinite(policy[key]) ? policy[key] : ''}
              onChange={e => patch({ policy: { ...policy, [key]: e.target.value === '' ? NaN : Number(e.target.value) } })} />
            <small>{min} – {max}</small>
          </label>)}
        </div>
        <small>轮次只限制本流程可发送的次数。每次发送都要确认，不授予文件、命令或额外付费权限。</small>
        {agents > policy.maxAgentTurns && <p className="wf-note">共有 {agents} 个 Agent 节点。
          {policy.maxAgentTurns === 0 ? '零轮次可保存草稿，启动前需调整预算或改为人工交付。' : '当前轮次不足，增加预算后才能启动。'}
        </p>}
      </section>
      <div className="wf-line">
        <strong>节点与依赖 · {nodes.length} / {limits.nodes}</strong>
        <button type="button" disabled={nodes.length >= limits.nodes} onClick={add}>添加后续节点</button>
      </div>
      <div className="wf-columns">
        <NodePicker nodes={nodes} selected={selected} choose={setSelected} />
        <NodeEditor key={selected} node={active} nodes={nodes} remove={remove}
          update={changes => patch({ nodes: nodes.map(node => node === active ? { ...node, ...changes } : node) })} />
      </div>
    </fieldset>
    {error && <p className="wf-error" role="alert">{error}</p>}
    <div className="wf-line">
      <small role="status">{validation || '保存后可在详情页手动启动。'}</small>
      <button type="button" className="wf-primary" disabled={!!validation || saving} onClick={save}>
        {saving ? '正在保存…' : '保存草稿'}
      </button>
    </div>
  </div>
}
