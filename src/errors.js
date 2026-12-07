/**
 * Surfaces runtime errors in the page instead of a silent black screen:
 * useful when WebGL is unavailable or a shader fails to compile.
 */
export function installErrorOverlay() {
  const show = (title, detail) => {
    let el = document.getElementById('fatal-error');
    if (!el) {
      el = document.createElement('div');
      el.id = 'fatal-error';
      document.body.appendChild(el);
    }
    el.innerHTML = '';
    const h = document.createElement('strong');
    h.textContent = title;
    const p = document.createElement('pre');
    p.textContent = detail;
    el.append(h, p);
  };

  window.addEventListener('error', (event) => {
    show('Runtime error', event.message ?? String(event.error));
  });

  window.addEventListener('unhandledrejection', (event) => {
    show('Unhandled promise rejection', String(event.reason?.message ?? event.reason));
  });

  return { show };
}
