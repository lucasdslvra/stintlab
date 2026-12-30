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
          <span className={`tag ml-1 ${found ? '' : 'tag-warn'}`}>{found ? 'Trouvé' : 'Introuvable'}</span>
        )}
        <div className="hint wrap-anywhere select-text">{text}</div>
      </div>
      {children}
    </div>
  )
}
