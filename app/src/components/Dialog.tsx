import { useEffect, useRef, type ReactNode } from 'react'

interface Props {
  title: string
  onClose: () => void
  children: ReactNode
}

/** Fenêtre par-dessus l'écran. Échap la ferme. */
export function Dialog({ title, onClose, children }: Props) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    ref.current?.showModal()
  }, [])
  return (
    <dialog
      ref={ref}
      onClose={onClose}
      aria-label={title}
      className="m-auto w-[min(560px,92vw)] rounded border-2 border-ink bg-white p-7 text-ink backdrop:bg-black/50"
    >
      <h2 className="h2 mb-4">{title}</h2>
      {children}
    </dialog>
  )
}
