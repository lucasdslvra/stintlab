import { probable } from '../help'
import type { Difference } from '../setup'

interface Props {
  list: Difference[]
  empty: string
  /** Montre aussi ce que chaque changement devrait apporter et coûter. */
  effects?: boolean
}

export function Changes({ list, empty, effects }: Props) {
  if (list.length === 0) return <p>{empty}</p>
  return (
    <ul>
      {list.map((change) => {
        const { key, name, from, to } = change
        const effect = effects ? probable(change) : null
        return (
          <li key={key} className="border-t-2 border-ink py-2.5">
            <div className="flex flex-wrap items-center justify-between gap-x-3.5 gap-y-1.5">
              <span className={effects ? 'font-semibold' : ''}>{name}</span>
              <b className="tabular-nums">
                {from} → {to}
              </b>
            </div>
            {effect && (
              <p className="mt-1 text-[15px]">
                <b>+</b> {effect.gain}
                <br />
                <b>−</b> {effect.cost}
              </p>
            )}
          </li>
        )
      })}
    </ul>
  )
}
