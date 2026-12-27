import { useLayoutEffect, useRef, useState } from 'react'
import { Files, GitBranch, GitCompare, RefreshCw, X } from 'lucide-react'
import {
  canChangeWorktree, changeLabel, changeWorktree, gitDiff, gitFailure, gitStatus, validBranch,
  type GitReport,
} from './projectGit'
import './projectGit.css'

type Props = {
  projectId: number
  boundAtMs: number
  disabled: boolean
  onBusy: (busy: boolean) => void
  onBound: () => void
}

type Patch = { change: number; text: string }

function Diff({ patch, onClose }: { patch: Patch; onClose: () => void }) {
  const ref = useRef<HTMLPreElement>(null)
  useLayoutEffect(() => { ref.current?.focus() }, [patch])
  return (
    <div className="pg-diff">
      <button tabIndex={0} type="button" onClick={onClose}><X size={14} aria-hidden="true" />关闭差异</button>
      <pre tabIndex={0} ref={ref} aria-label="文件差异" onKeyDown={event => {
        if (event.key === 'Escape') { event.stopPropagation(); onClose() }
      }}>
        {patch.text.split('\n').map((line, i) => (
          <span key={i} data-kind={line.startsWith('+') ? 'add' : line.startsWith('-') ? 'remove' :
            line.startsWith('@@') ? 'hunk' : undefined}>{line}{'\n'}</span>
        ))}
      </pre>
    </div>
  )
}

export function ProjectGitPanel({ projectId, boundAtMs, disabled, onBusy, onBound }: Props) {
  const [report, setReport] = useState<GitReport | null>(null)
  const [tab, setTab] = useState<'changes' | 'trees' | 'branches'>('changes')
  const [patch, setPatch] = useState<Patch | null>(null)
  const [name, setName] = useState('')
  const [notice, setNotice] = useState('')
  const [progress, setProgress] = useState('')
  const mounted = useRef(false)
  const pending = useRef(false)
  const focused = useRef<HTMLButtonElement | null>(null)
  const scope = { projectId, boundAtMs }
  const busy = !!progress || disabled
  const current = report?.trees.find(tree => tree.current)
  const canChange = report && canChangeWorktree(report)

  // Old controls must not start a new request after a refresh or A → B → A.
  let currentView = false
  useLayoutEffect(() => {
    currentView = true
    return () => { currentView = false }
  })
  useLayoutEffect(() => {
    mounted.current = true
    return () => { mounted.current = false }
  }, [])

  async function run<T>(label: string, task: () => Promise<T>, done: (value: T) => void, keepOn: string[] = []) {
    if (!currentView || !mounted.current || pending.current || busy) return
    pending.current = true
    onBusy(true)
    setProgress(label)
    setNotice('')
    setPatch(null)
    try {
      const result = await task()
      if (mounted.current) done(result)
    } catch (e) {
      if (!mounted.current) return
      if (typeof e !== 'string' || !keepOn.includes(e)) {
        setReport(null)
        setName('')
      }
      setNotice(gitFailure(e))
    } finally {
      pending.current = false
      if (mounted.current) {
        setProgress('')
        onBusy(false)
      }
    }
  }

  function inspect() {
    void run('正在核对本地改动…', () => gitStatus(scope), value => {
      setReport(value)
      setName('')
    })
  }

  function changed(didChange: boolean) {
    if (didChange) {
      setReport(null)
      setName('')
      onBound()
    } else setNotice('已取消，绑定保持不变。')
  }

  function closePatch() {
    setPatch(null)
    focused.current?.focus()
  }

  function chooseTab(value: typeof tab) {
    setTab(value)
    setPatch(null)
    setNotice('')
  }

  return (
    <div className="project-git" role="group" aria-label="本地 Git" aria-busy={!!progress}>
      <div className="pg-row">
        {current && <strong className="pg-current">
          <GitBranch size={15} aria-hidden="true" />
          <bdi>{current.branch ?? '分离 HEAD'}</bdi>
          <code title={current.commit ?? undefined}>{current.commit?.slice(0, 10) ?? '暂无提交'}</code>
        </strong>}
        <button tabIndex={0} type="button" className="pg-trigger" disabled={busy} onClick={inspect}>
          {report ? <RefreshCw size={14} aria-hidden="true" /> : <GitCompare size={15} aria-hidden="true" />}
          {report ? '刷新状态' : '查看改动与工作树'}
        </button>
        {report && <button tabIndex={0} type="button" disabled={busy} onClick={() => {
          setReport(null); setName(''); setPatch(null); setNotice(''); setTab('changes')
        }}>收起</button>}
      </div>
      {(progress || notice) && <p role="status">{progress || notice}</p>}
      {report && current && <>
        <div className="pg-tabs">
          <button tabIndex={0} type="button" aria-pressed={tab === 'changes'} disabled={busy} onClick={() => chooseTab('changes')}>
            <Files size={14} aria-hidden="true" />文件改动 {report.changes.length}{report.truncated && '+'}
          </button>
          <button tabIndex={0} type="button" aria-pressed={tab === 'branches'} disabled={busy} onClick={() => chooseTab('branches')}>
            本地分支 {report.branches.length}{report.branchesPartial && '+'}
          </button>
          <button tabIndex={0} type="button" aria-pressed={tab === 'trees'} disabled={busy} onClick={() => chooseTab('trees')}>
            <GitBranch size={14} aria-hidden="true" />工作树 {report.trees.length}
          </button>
        </div>
        {report.operation && <p>仓库有操作锁、冲突或进行中的任务。</p>}
        {report.partial && <p>部分工作树无法核对。仅列出可识别的同级登记。</p>}
        {report.hidden > 0 && <p>有 {report.hidden} 条敏感或无法安全检查的路径已隐藏。</p>}
        {report.truncated && <p>仅列出前 {report.changes.length} 项改动。</p>}
        {tab === 'branches' && <>
          {report.branchesPartial && <p>部分分支无法安全读取或超出列表上限。</p>}
          {!report.branches.length && <p>暂无可显示的本地分支。</p>}
          <ul className="pg-list">
            {report.branches.map(branch => (
              <li key={branch.name} className="pg-row">
                <bdi className="pg-tree">{branch.name}</bdi>
                {branch.name === current.branch && <strong>当前</strong>}
                <code title={branch.commit}>{branch.commit.slice(0, 12)}</code>
              </li>
            ))}
          </ul>
        </>}
        {tab === 'changes' && <>
          {!report.changes.length && <p>{report.hidden || report.operation || report.truncated ? '暂无可展示的文件改动。' : '未发现已跟踪或未跟踪的文件改动。'}</p>}
          <ul className="pg-list">
            {report.changes.map((file, index) => (
              <li key={file.path}>
                <button tabIndex={0} className="pg-file" type="button" disabled={busy}
                  aria-expanded={patch?.change === index} onClick={event => {
                    if (patch?.change === index) { closePatch(); return }
                    focused.current = event.currentTarget
                    void run('正在核对文件差异…', () => gitDiff(scope, report, index),
                      text => setPatch({ change: index, text }), ['Protected', 'Limit'])
                  }}>
                  <bdi>{file.path}</bdi>
                  <span>{changeLabel(file.status)}</span>
                </button>
                {patch?.change === index && <Diff patch={patch} onClose={closePatch} />}
              </li>
            ))}
          </ul>
          <small>按原始内容和仓库内忽略规则比较，不运行过滤器。选择文件查看差异。</small>
        </>}
        {tab === 'trees' && <>
          {!canChange && <p>请先处理未提交改动、锁或未核对的记录，再创建或切换工作树。</p>}
          <ul className="pg-list">
            {report.trees.map((tree, index) => (
              <li className="pg-row" key={tree.name}>
                <div className="pg-tree">
                  <bdi>{tree.name}</bdi>
                  <small><bdi>{tree.branch ?? '分离 HEAD'}</bdi> · {tree.commit?.slice(0, 10) ?? '暂无提交'}{tree.locked && ' · 已锁定'}</small>
                </div>
                {tree.current ? <strong>当前</strong> : <button tabIndex={0} type="button"
                  disabled={busy || !canChange || tree.locked || !tree.commit}
                  aria-label={'切换到 ' + tree.name}
                  onClick={() => void run('正在核对工作树…', () => changeWorktree(scope, report,
                    { op: 'switch', worktree: index }), changed)}>切换</button>}
              </li>
            ))}
          </ul>
          {canChange && current.commit && <div className="pg-new">
            <label>从当前提交创建工作树
              <input type="text" value={name} disabled={busy} autoComplete="off" autoCapitalize="none"
                maxLength={48} spellCheck={false} placeholder="新分支名，例如 review-1"
                onChange={event => setName(event.currentTarget.value)} />
            </label>
            <button tabIndex={0} type="button" disabled={busy || !validBranch(name)}
              onClick={() => void run('正在核对新工作树…', () => changeWorktree(scope, report,
                { op: 'create', branch: name }), changed, ['Name', 'Collision'])}>创建并切换…</button>
            <small>{name && !validBranch(name)
              ? gitFailure('Name')
              : '将在主仓库旁新建目录。请在系统确认框中核对分支和路径。'}</small>
          </div>}
          <small>仅切换项目的目录绑定，保留原工作树。切换后请重新确认项目交接。</small>
        </>}
      </>}
    </div>
  )
}
