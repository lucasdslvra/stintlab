import { getCurrentWindow } from '@tauri-apps/api/window'
import type { Snapshot } from '../api'

export type Screen = 'drive' | 'analyse' | 'tune' | 'compare' | 'strategy' | 'setups' | 'history' | 'settings'

interface Link {
  label: string
  screen: Screen
  /** Tracé de l'icône, dans un carré de 16. */
  icon: string
}

const SESSION: Link[] = [
  { label: 'Rouler', screen: 'drive', icon: 'M8 13.5a5.5 5.5 0 1 1 5.5-5.5M8 8l3-3' },
  { label: 'Analyser', screen: 'analyse', icon: 'M2 2.5v11h12M4.5 10l2.5-4 2.5 2.5L13 4' },
  { label: 'Régler', screen: 'tune', icon: 'M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7M10.5 3v3M5.5 10v3' },
  {
    label: 'Comparer',
    screen: 'compare',
    icon: 'M5 2.5v11M11 2.5v11M2.5 5.5L5 2.5l2.5 3M8.5 10.5l2.5 3 2.5-3',
  },
  { label: 'Stratégie', screen: 'strategy', icon: 'M3.5 14V2.5M3.5 3h9l-2 3 2 3h-9' },
]
const LIBRARY: Link[] = [
  { label: 'Setups', screen: 'setups', icon: 'M3 2.5h7l3 3v8H3zM10 2.5v3h3' },
  {
    label: 'Historique',
    screen: 'history',
    icon: 'M8 4.5V8l2.5 1.5M2.5 8a5.5 5.5 0 1 0 1.7-4L2.5 5.5V2.5',
  },
  {
    label: 'Paramètres',
    screen: 'settings',
    icon: 'M8 5.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4zM8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6L5 5M11 11l1.4 1.4M12.4 3.6L11 5M5 11l-1.4 1.4',
  },
]

interface TitleBarProps {
  session?: Snapshot['session']
  onChangeGame?: () => void
}

export function TitleBar({ session, onChangeGame }: TitleBarProps) {
  return (
    <header data-tauri-drag-region className="flex h-9 shrink-0 border-b border-line bg-chrome">
      {onChangeGame ? (
        <button onClick={onChangeGame} title="Changer de jeu" className="w-46 px-4 text-left font-semibold hover:text-link">
          StintLab
        </button>
      ) : (
        <strong className="pointer-events-none w-46 self-center px-4 font-semibold">StintLab</strong>
      )}
      <span className="pointer-events-none min-w-0 flex-1 self-center truncate pr-13 text-center text-sm text-muted">
        {session && `${session.car_name}, ${session.track_name}`}
      </span>
      <div className="flex">
        <WindowButton label="Réduire" path="M2 7h10" onClick={() => getCurrentWindow().minimize()} />
        <WindowButton label="Agrandir" path="M2.5 2.5h9v9h-9z" onClick={() => getCurrentWindow().toggleMaximize()} />
        <WindowButton
          label="Fermer"
          path="M2.5 2.5l9 9M11.5 2.5l-9 9"
          className="hover:bg-[#c42b1c] hover:text-white"
          onClick={() => getCurrentWindow().close()}
        />
      </div>
    </header>
  )
}

interface WindowButtonProps {
  label: string
  path: string
  className?: string
  onClick: () => Promise<void>
}

function WindowButton({ label, path, className = 'hover:bg-hover hover:text-ink', onClick }: WindowButtonProps) {
  return (
    <button
      aria-label={label}
      onClick={() => void onClick()}
      className={`grid w-11 place-items-center text-muted -outline-offset-2! ${className}`}
    >
      <svg width="12" height="12" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden>
        <path d={path} />
      </svg>
    </button>
  )
}

interface RailProps {
  screen: Screen
  onNavigate: (screen: Screen) => void
}

export function Rail({ screen, onNavigate }: RailProps) {
  const group = (title: string, links: Link[]) => (
    <nav aria-label={title} className="px-2 py-1.5">
      <p className="px-2 py-1.5 text-sm text-muted" aria-hidden>
        {title}
      </p>
      {links.map(({ label, screen: target, icon }) => (
        <button
          key={target}
          aria-current={target === screen ? 'page' : undefined}
          onClick={() => onNavigate(target)}
          className="group mb-px flex h-8 w-full items-center gap-2.5 rounded-[3px] px-2 text-soft hover:bg-raised hover:text-ink aria-[current=page]:bg-accent-soft aria-[current=page]:text-white"
        >
          <svg
            width="16"
            height="16"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.3"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="group-aria-[current=page]:text-link"
            aria-hidden
          >
            <path d={icon} />
          </svg>
          {label}
        </button>
      ))}
    </nav>
  )
  return (
    <div className="w-46 shrink-0 overflow-y-auto border-r border-line bg-chrome py-1.5">
      {group('Séance', SESSION)}
      {group('Bibliothèque', LIBRARY)}
    </div>
  )
}
