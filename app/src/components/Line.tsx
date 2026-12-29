import type { ReactNode } from 'react'

interface LineProps {
  title: string
  text: string
  found?: boolean
  children?: ReactNode
}

/** Une ligne de réglage : son nom, son explication et ses boutons. */
export function Line({ title, text, found, children }: LineProps) {
  return (
    <div className="line">
      <div className="min-w-0 flex-1">
        <b>{title}</b>{' '}
        {found !== undefined && (
          <span className={`tag ${found ? '' : 'bg-accent'}`}>{found ? 'Trouvé' : 'Introuvable'}</span>
        )}
        <div className="hint break-words select-text">{text}</div>
      </div>
      {children}
    </div>
  )
}
