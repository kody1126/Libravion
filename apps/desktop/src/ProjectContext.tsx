import { BookOpenText, X } from 'lucide-react'
import { useLayoutEffect, useRef, useState } from 'react'
import { ProjectContextDialog } from './ProjectContextDialog'
import {
  discardApproval, matchesDestination, type ProjectHandoff, type ProjectScope,
} from './projectContextModel'
import './projectContext.css'

// The send handler and the visible control must use the same approval. Keep it
// separate from reusable text drafts and invalidate on the first scope change.
export function useProjectContext(target: ProjectScope, onNewInProject?: () => void) {
  const [open, setOpen] = useState(false)
  const [attached, setAttached] = useState<ProjectHandoff | null>(null)
  const [stale, setStale] = useState(false)
  const pending = useRef<ProjectHandoff | null>(null)
  const previous = useRef(target)
  const { projectId, agentId, modelId, scope, text } = target
  const visible = attached && matchesDestination(attached, target) ? attached : null

  function detach() {
    const active = pending.current
    if (active) discardApproval(active.projectId, active.ticket)
    pending.current = null
    setAttached(null)
    setStale(false)
  }

  useLayoutEffect(() => {
    const old = previous.current
    previous.current = target
    const moved = old.projectId !== projectId || old.scope !== scope || old.agentId !== agentId
    const changed = old.modelId !== modelId || old.text !== text
    if (!moved && !changed) return
    setOpen(false)
    const needsReview = !moved && (pending.current !== null || stale)
    detach()
    setStale(needsReview)
  }, [projectId, agentId, scope, modelId, text])

  useLayoutEffect(() => () => {
    const active = pending.current
    if (active) discardApproval(active.projectId, active.ticket)
    pending.current = null
  }, [])

  useLayoutEffect(() => {
    if (!attached) return
    const expiry = window.setTimeout(() => {
      if (pending.current !== attached) return
      detach()
      setOpen(false)
      setStale(true)
    }, 10 * 60 * 1000)
    return () => window.clearTimeout(expiry)
  }, [attached])

  function attach(value: ProjectHandoff) {
    if (!matchesDestination(value, previous.current)) {
      discardApproval(value.projectId, value.ticket)
      return
    }
    pending.current = value
    setAttached(value)
    setStale(false)
    setOpen(false)
  }

  let current = false
  useLayoutEffect(() => {
    current = true
    return () => { current = false }
  })

  const blocked = open || stale || (attached !== null && !visible)
  function take(): ProjectHandoff | null | undefined {
    if (!current || !agentId || blocked || (pending.current !== null && pending.current !== visible)) return null
    if (!visible) return undefined
    // A second submit in the same render must not reuse this attachment.
    if (pending.current !== visible) return null
    pending.current = null
    setAttached(null)
    return visible
  }

  return {
    take, blocked,
    control: projectId === null ? null : (
      <div className="pc-control">
        <button tabIndex={0} type="button" className="pc-open" aria-haspopup="dialog" aria-expanded={open}
          title={stale ? '交接已过期或内容有变动，请重新预览或移除' : '管理项目记录，选择要交接的内容'}
          onClick={() => setOpen(true)}>
          <BookOpenText size={15} aria-hidden="true" />
          {stale ? '重新预览交接' : visible ? '已附 ' + visible.items.length + ' 条记录' : '项目上下文'}
        </button>
        {(stale || visible) && (
          <button tabIndex={0} type="button" className="pc-detach" aria-label="移除本次交接" title="移除本次交接" onClick={detach}>
            <X size={14} aria-hidden="true" />
          </button>
        )}
        {open && (
          <ProjectContextDialog key={String(projectId) + '-' + scope} projectId={projectId}
            destination={agentId ? { agentId, modelId, text: text.trim() } : null} attached={visible}
            onClose={() => setOpen(false)} onAttach={attach} onDetach={detach}
            onNewInProject={onNewInProject} />
        )}
      </div>
    ),
  }
}
