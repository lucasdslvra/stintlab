import type { Difference } from '../setup'

export function Changes({ list, empty }: { list: Difference[]; empty: string }) {
  if (list.length === 0) return <p>{empty}</p>
  return (
    <ul>
      {list.map(({ key, name, from, to }) => (
        <li key={key} className="line">
          <span>{name}</span>
          <b className="tabular-nums">
            {from} → {to}
          </b>
        </li>
      ))}
    </ul>
  )
}
