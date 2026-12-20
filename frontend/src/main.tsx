import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { OverlayHud } from './overlay/OverlayHud';
import { OverlayPanel } from './overlay/OverlayPanel';
import './styles/app.css';

// The shipped app is not a browser: no devtools and no browser right-click
// menu. Text fields keep theirs (copy/paste); components with their own
// <ContextMenu> call preventDefault themselves.
if (!import.meta.env.DEV) {
  window.addEventListener('contextmenu', (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest('input, textarea, [contenteditable="true"]')) return;
    event.preventDefault();
  });
  window.addEventListener('keydown', (event) => {
    const devtools =
      event.key === 'F12' ||
      (event.ctrlKey && event.shiftKey && ['I', 'J', 'C'].includes(event.key.toUpperCase()));
    if (devtools) event.preventDefault();
  });
}

const container = document.getElementById('root');
if (!container) {
  throw new Error('Root element #root not found');
}

// The performance overlay's windows load this same page with a hash.
const view = window.location.hash;
if (view === '#overlay') document.documentElement.classList.add('overlay-window');
const Root = view === '#overlay' ? OverlayHud : view === '#overlay-panel' ? OverlayPanel : App;

createRoot(container).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
