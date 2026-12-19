import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))

function run(program, args) {
  const result = spawnSync(program, args, { cwd: root, stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) process.exit(result.status ?? 1)
}

run('cargo', [
  'rustc', '--locked', '--release', '--package', 'aether-engine', '--lib',
  '--target', 'wasm32-unknown-unknown', '--target-dir', 'target/web', '--crate-type', 'cdylib',
  '--', '-C', 'strip=symbols',
])
run(process.execPath, ['node_modules/typescript/bin/tsc', '--noEmit'])
run(process.execPath, ['node_modules/vite/bin/vite.js', 'build', '--mode', 'web'])
