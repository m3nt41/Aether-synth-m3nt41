import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwind from '@tailwindcss/vite'

export default defineConfig(({ mode }) => ({
  plugins: [react(), tailwind(), ...(mode === 'web' ? [{
    name: 'aether-web-entry',
    transformIndexHtml: {
      order: 'pre' as const,
      handler: (html: string) => html.replace('/src/main.tsx', '/src/web/main.tsx'),
    },
  }] : [])],
  ...(mode === 'web' ? { base: './', build: { outDir: 'dist-web', assetsInlineLimit: 0 } } : {}),
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1',
    watch: { ignored: ['**/target/**', '**/.toolchain/**', '**/src-tauri/**'] },
  },
  clearScreen: false,
}))
