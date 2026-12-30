import type { ReactNode } from 'react'

interface Props {
  title: string
  text?: ReactNode
  /** Boutons, à droite. */
  children?: ReactNode
}

export function Banner({ title, text, children }: Props) {
  return (
    <section className="flex shrink-0 flex-wrap items-center justify-between gap-x-6 gap-y-2.5 border-b border-line px-4 py-3">
      <div className="min-w-0 flex-[1_1_380px]">
        <h1 className="text-[19px] leading-tight">{title}</h1>
        {text && <div className="mt-0.5 text-muted">{text}</div>}
      </div>
      {children && <div className="flex flex-wrap items-center gap-2">{children}</div>}
    </section>
  )
}

export function Problem({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="shrink-0 bg-loss-soft px-4 py-2 text-loss-ink select-text">
      {children}
    </p>
  )
}

export function Notice({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="shrink-0 border-b border-line bg-accent-soft px-4 py-2">
      {children}
    </p>
  )
}
