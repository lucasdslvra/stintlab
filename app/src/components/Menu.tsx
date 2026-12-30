import { useEffect, useRef, useState } from 'react'

interface Item {
  label: string
  onClick: () => void
}

/** Un bouton qui déplie les actions moins courantes. */
export function Menu({ label, items }: { label: string; items: (Item | false | undefined)[] }) {
  const [open, setOpen] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    const outside = (e: Event) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false)
    }
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false)
    }
    document.addEventListener('pointerdown', outside)
    document.addEventListener('focusin', outside)
    document.addEventListener('keydown', escape)
    return () => {
      document.removeEventListener('pointerdown', outside)
      document.removeEventListener('focusin', outside)
      document.removeEventListener('keydown', escape)
    }
  }, [open])
  return (
    <div ref={box} className="relative">
      <button className="btn-outline" aria-expanded={open} onClick={() => setOpen(!open)}>
        {label}
      </button>
      {open && (
        <div className="absolute top-9 left-0 z-4 flex min-w-50 flex-col rounded-[3px] border border-edge bg-raised p-1 shadow-[0_8px_24px_#0008]">
          {items.map(
            (item) =>
              item && (
                <button
                  key={item.label}
                  className="min-h-7.5 rounded-xs px-2.5 text-left whitespace-nowrap hover:bg-accent hover:text-white"
                  onClick={() => {
                    setOpen(false)
                    item.onClick()
                  }}
                >
                  {item.label}
                </button>
              ),
          )}
        </div>
      )}
    </div>
  )
}
