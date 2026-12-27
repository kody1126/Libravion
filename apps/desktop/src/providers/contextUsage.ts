import type { PreviewSession, PreviewTurn } from '../nativePreviewModel'
import type { PreviewStream } from '../previewHost'

/** An ACP context window is independent of subscription or API balances. */
export type ContextUsage = { used: number; size: number }

export function parseContextUsage(value: unknown): ContextUsage | null {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null
  const { used, size } = value as Partial<ContextUsage>
  if (typeof used !== 'number' || !Number.isSafeInteger(used) || used < 0 ||
      typeof size !== 'number' || !Number.isSafeInteger(size) || size <= 0 || used > size) return null
  return { used, size }
}

export function savedContextUsage(session: PreviewSession, turn: PreviewTurn) {
  const outcome = turn.outcome
  if (turn.state !== 'completed' || !outcome || !session.nativeSessionId ||
      outcome.sessionId !== session.nativeSessionId || !outcome.runtimeId ||
      !turn.request || outcome.requestId !== turn.request || !Array.isArray(outcome.usageUpdates)) return null
  return parseContextUsage(outcome.usageUpdates.at(-1))
}

export function streamingContextUsage(session: PreviewSession, stream: PreviewStream | null) {
  if (!stream || !stream.request || !stream.runtime || !session.nativeSessionId ||
      stream.agent !== session.agent || stream.id !== session.id || stream.nativeSession !== session.nativeSessionId)
    return null
  return parseContextUsage(stream.contextUsage)
}
