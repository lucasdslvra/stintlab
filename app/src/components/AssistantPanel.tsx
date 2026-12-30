import { useState } from 'react'
import { api, type Said } from '../api'
import { Dialog, DialogActions } from './Dialog'

/** Ce que l'assistant vient de dire, pour qui l'a mal entendu. */
export function AssistantPanel({ said, on }: { said: Said | null; on: boolean }) {
  const [log, setLog] = useState<Said[] | null>(null)
  const toggle = async () => api.setAssistant({ ...(await api.assistant()), on: !on })
  return (
    <section>
      <div className="heading">
        <h2>Assistant vocal</h2>
        <button className="switch" aria-label="Assistant vocal" aria-pressed={on} onClick={() => void toggle()} />
      </div>
      {said ? (
        <div className="line">
          <span className="min-w-0 flex-1 select-text">{said.text}</span>
          <button className="btn-outline" onClick={() => void api.said().then(setLog)}>
            Tout relire
          </button>
        </div>
      ) : (
        <p className="hint pt-1.75">{on ? 'Il te parlera dès que tu prendras la piste.' : 'Il ne dira rien pendant que tu roules.'}</p>
      )}
      {log && (
        <Dialog title="Ce que l’assistant a dit" onClose={() => setLog(null)}>
          <ul className="max-h-[60vh] overflow-y-auto" tabIndex={0}>
            {log.map((s, i) => (
              <li key={log.length - i} className="line">
                <span className="min-w-0 flex-1 select-text">{s.text}</span>
                <span className="hint">Tour {s.lap}</span>
              </li>
            ))}
          </ul>
          <DialogActions>
            <button className="btn" onClick={() => setLog(null)}>
              Fermer
            </button>
          </DialogActions>
        </Dialog>
      )}
    </section>
  )
}
