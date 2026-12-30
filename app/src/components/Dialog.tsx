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
      className="mx-auto mt-[12vh] w-[min(520px,92vw)] rounded-[5px] border border-edge bg-panel px-5 py-4.5 text-ink shadow-[0_18px_60px_#000a] backdrop:bg-[#07080aa8]"
    >
      <h2 className="mb-3.5 text-[16px] leading-tight">{title}</h2>
      {children}
    </dialog>
  )
}

/** Les boutons du bas, l'action principale en premier. */
export function DialogActions({ children }: { children: ReactNode }) {
  return <div className="mt-3.5 flex flex-wrap gap-2 border-t border-line pt-3.5">{children}</div>
}
