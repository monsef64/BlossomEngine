import { defineConfig } from 'vite';

export default defineConfig({
  // Relative asset URLs: works on a preview host, a sub-path or GitHub Pages.
  base: './',
  server: {
    host: '0.0.0.0',
    // Allow the sandbox preview host (and any tunnel) to load the dev server.
    allowedHosts: true,
  },
  preview: {
    host: '0.0.0.0',
    allowedHosts: true,
  },
});
