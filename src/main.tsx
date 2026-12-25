import React from 'react';
import ReactDOM from 'react-dom/client';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { translate } from './i18n';
import App from './App';
import './styles.css';
document.documentElement.dataset.theme = 'dark';
document.addEventListener('contextmenu', event => event.preventDefault());
const root = ReactDOM.createRoot(document.getElementById('root')!);
if (isTauri()) {
  function reportError(rejection: boolean, reason: unknown, line = 0, column = 0) {
    const category = reason instanceof Error ? reason.name : 'Error';
    void invoke('frontend_error', { rejection, category, line, column }).catch(() => {});
  }
  window.addEventListener('error', event => reportError(false, event.error, event.lineno, event.colno));
  window.addEventListener('unhandledrejection', event => reportError(true, event.reason));
  root.render(<React.StrictMode><App/></React.StrictMode>);
} else {
  const locale = /^zh(?:-|$)/i.test(navigator.language) ? 'zh-CN' : 'en';
  document.documentElement.lang = locale;
  root.render(<p>{translate(locale, 'Open ToolDeck in its desktop window.')}</p>);
}
