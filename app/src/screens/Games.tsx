import type { Snapshot } from '../api'
import { WindowButtons } from '../components/Header'

/** Les jeux prévus. Seul Assetto Corsa est pris en charge pour l'instant. */
const GAMES = [
  { id: 'ac', name: 'Assetto Corsa', available: true },
  { id: 'acc', name: 'Assetto Corsa Competizione', available: false },
  { id: 'lmu', name: 'Le Mans Ultimate', available: false },
  { id: 'evo', name: 'Assetto Corsa EVO', available: false },
]

function acStatus({ connection, game_found }: Snapshot): string {
  if (connection !== 'waiting') return 'Le jeu est lancé'
  return game_found ? 'Installé sur ce PC' : 'Dossier du jeu à indiquer'
}

export function Games({ snapshot, onChoose }: { snapshot: Snapshot; onChoose: () => void }) {
  return (
    <div className="flex h-full flex-col">
      <header data-tauri-drag-region className="flex min-h-13 shrink-0 bg-ink pl-8 text-white">
        <strong className="pointer-events-none mr-auto self-center text-[21px] font-extrabold">StintLab</strong>
        <WindowButtons />
      </header>
      <div className="flex-1 overflow-y-auto">
        <section className="bg-accent px-8 py-7">
          <h1 className="text-[clamp(30px,3vw,42px)] leading-none font-extrabold tracking-tight [font-stretch:88%]">
            Tu roules sur quel jeu ?
          </h1>
          <p className="mt-1.5 text-[17px] leading-snug">
            StintLab marche avec Assetto Corsa. Les autres jeux arriveront plus tard.
          </p>
        </section>
        <main className="px-8 py-7">
          <ul className="grid grid-cols-[repeat(auto-fit,minmax(260px,1fr))] gap-5">
            {GAMES.map(({ id, name, available }) => (
              <li key={id}>
                <button
                  disabled={!available}
                  autoFocus={available}
                  onClick={onChoose}
                  className="group flex min-h-64 w-full flex-col items-start justify-between rounded border-2 border-ink p-6 text-left enabled:hover:bg-accent disabled:cursor-default disabled:border-[#c9c9c4] disabled:bg-mist disabled:text-muted"
                >
                  <span className="text-[28px] leading-tight font-extrabold [font-stretch:88%]">{name}</span>
                  {available ? (
                    <span className="flex w-full items-center justify-between gap-3">
                      <span>{acStatus(snapshot)}</span>
                      <span className="btn group-hover:bg-ink">Choisir</span>
                    </span>
                  ) : (
                    <span className="flex items-center gap-2.5 font-semibold">
                      <Lock />
                      Pas encore disponible
                    </span>
                  )}
                </button>
              </li>
            ))}
          </ul>
        </main>
      </div>
    </div>
  )
}

function Lock() {
  return (
    <svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
      <path d="M4 9h12v8H4zM6.5 9V6a3.5 3.5 0 0 1 7 0v3" />
    </svg>
  )
}
