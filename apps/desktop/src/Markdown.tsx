// Renders an answer as Markdown. Every element comes from React, so the
// answer text can never inject markup into the shell.

import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Check, Copy } from 'lucide-react'
import { copyToClipboard } from './clipboard'
import { inlineText, parseMarkdown, type Block, type Inline } from './markdownParser'
import './markdown.css'

function renderInline(items: Inline[], keyPrefix: string): ReactNode[] {
  return items.map((item, index) => {
    const key = keyPrefix + ':' + index
    switch (item.kind) {
      case 'text':
        return <span key={key}>{item.value}</span>
      case 'code':
        return <code key={key} className="lr-md-code">{item.value}</code>
      case 'strong':
        return <strong key={key}>{renderInline(item.children, key)}</strong>
      case 'em':
        return <em key={key}>{renderInline(item.children, key)}</em>
      case 'strike':
        return <s key={key}>{renderInline(item.children, key)}</s>
      case 'link':
        return <a key={key} href={item.href} target="_blank" rel="noreferrer noopener">{renderInline(item.children, key)}</a>
    }
  })
}

function CodeBlock({ lang, value }: { lang: string; value: string }) {
  const [copied, setCopied] = useState(false)
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null)
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current)
  }, [])
  return (
    <figure className="lr-md-codeblock">
      <figcaption className="lr-md-codebar">
        <span className="lr-md-lang">{lang || 'text'}</span>
        <button
          type="button"
          className="lr-md-copy"
          aria-label={copied ? '已复制代码' : '复制代码'}
          onClick={async () => {
            const ok = await copyToClipboard(value)
            if (!ok) return
            setCopied(true)
            if (timer.current) clearTimeout(timer.current)
            timer.current = setTimeout(() => setCopied(false), 1600)
          }}
        >
          {copied ? <Check size={12} aria-hidden="true" /> : <Copy size={12} aria-hidden="true" />}
          <span>{copied ? '已复制' : '复制'}</span>
        </button>
      </figcaption>
      <pre className="lr-md-pre"><code>{value}</code></pre>
    </figure>
  )
}

function renderBlock(block: Block, key: string): ReactNode {
  switch (block.kind) {
    case 'paragraph':
      return <p key={key} className="lr-md-paragraph">{renderInline(block.children, key)}</p>
    case 'heading': {
      // A message never owns the page heading levels: the title of the
      // surface stays the only h1.
      const level = Math.min(6, block.level + 2)
      const Tag = ('h' + level) as 'h3'
      return <Tag key={key} className="lr-md-heading">{renderInline(block.children, key)}</Tag>
    }
    case 'code':
      return <CodeBlock key={key} lang={block.lang} value={block.value} />
    case 'list':
      return block.ordered
        ? <ol key={key} className="lr-md-list">{block.items.map((item, index) => (
          <li key={key + ':' + index} className={item.checked === null ? undefined : 'lr-md-task'}>
            {item.checked !== null && (
              <span className={'lr-md-check' + (item.checked ? ' is-done' : '')} aria-hidden="true">
                {item.checked ? '☑' : '☐'}
              </span>
            )}
            <span>{renderInline(item.children, key + ':' + index)}</span>
          </li>
        ))}</ol>
        : <ul key={key} className="lr-md-list">{block.items.map((item, index) => (
          <li key={key + ':' + index} className={item.checked === null ? undefined : 'lr-md-task'}>
            {item.checked !== null && (
              <span className={'lr-md-check' + (item.checked ? ' is-done' : '')} aria-hidden="true">
                {item.checked ? '☑' : '☐'}
              </span>
            )}
            <span>{renderInline(item.children, key + ':' + index)}</span>
          </li>
        ))}</ul>
    case 'quote':
      return <blockquote key={key} className="lr-md-quote">{block.blocks.map((child, index) => renderBlock(child, key + ':' + index))}</blockquote>
    case 'table':
      return (
        <div key={key} className="lr-md-tablewrap">
          <table className="lr-md-table">
            <thead>
              <tr>{block.header.map((cell, index) => (
                <th key={key + ':h' + index} scope="col" style={{ textAlign: block.align[index] ?? 'left' }}>
                  {renderInline(cell, key + ':h' + index)}
                </th>
              ))}</tr>
            </thead>
            <tbody>
              {block.rows.map((row, rowIndex) => (
                <tr key={key + ':r' + rowIndex}>
                  {row.map((cell, cellIndex) => (
                    <td key={key + ':r' + rowIndex + ':c' + cellIndex} style={{ textAlign: block.align[cellIndex] ?? 'left' }}>
                      {renderInline(cell, key + ':r' + rowIndex + ':c' + cellIndex)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )
    case 'rule':
      return <hr key={key} className="lr-md-rule" />
  }
}

// The parse is the expensive part of an answer, and a long conversation
// re-renders on every streamed chunk. The result is kept per value, and an
// answer that did not change is not rendered again at all.
export const Markdown = memo(function Markdown({ value }: { value: string }) {
  const blocks = useMemo(() => parseMarkdown(value), [value])
  return (
    <div className="lr-md">
      {blocks.map((block, index) => renderBlock(block, 'b' + index))}
    </div>
  )
})

export { inlineText }
