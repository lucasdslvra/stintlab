import type { ReactNode } from 'react'

interface Props {
  title: string
  text?: ReactNode
  /** Boutons, à droite. */
  children?: ReactNode
}

export function Banner({ title, text, children }: Props) {
  return (
    <section className="flex flex-wrap items-center justify-between gap-x-8 gap-y-3.5 bg-accent px-8 py-4.5">
      <div className="min-w-0 flex-[1_1_400px]">
        <h1 className="text-[clamp(30px,3vw,42px)] leading-none font-extrabold tracking-tight [font-stretch:88%]">
          {title}
        </h1>
        {text && <div className="mt-1.5 text-[17px] leading-snug">{text}</div>}
      </div>
      {children && <div className="flex flex-wrap items-center gap-2.5">{children}</div>}
    </section>
  )
}

export function Problem({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="bg-[#f8d9d6] px-8 py-3 font-semibold text-[#7d1610]">
      {children}
    </p>
  )
}
