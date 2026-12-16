import React from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import './index.css'

// Apply the saved theme before mounting React without an inline script.
try {
    if (window.localStorage.getItem('magnus-laser-reader-mode') === 'true') document.body.classList.add('reader-mode')
} catch {
    // The preference provider can still initialize from IndexedDB.
}

const container = document.getElementById('root')!
const root = createRoot(container)

root.render(
    <React.StrictMode>
        <App />
    </React.StrictMode>
)
