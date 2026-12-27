import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { isTauri } from '@tauri-apps/api/core'
import './design-tokens.css'
import './styles.css'
import './alpha2-narrow-window.css'
import { PreferencesWindow } from './PreferencesWindow'
import { Desktop } from './Desktop'
import { App } from './App'
import { createMockProvider } from './mock'
import './workbench.css'

const embedded = isTauri() || location.hostname === 'tauri.localhost'
const preferences = embedded && (window as Window & { __LIBRAVION_SETTINGS__?: boolean }).__LIBRAVION_SETTINGS__ === true
createRoot(document.getElementById('root')!).render(
  <StrictMode>{preferences ? <PreferencesWindow/> : embedded ? <Desktop/> : <App provider={createMockProvider()}/>}</StrictMode>
)
