# m3nt41 · AETHER SYNTH

Sintetizador atmosférico y estación de loops de ocho pistas para Windows 11 x64. El motor Rust procesa audio en WASAPI mediante CPAL. La interfaz Tauri funciona con WebView2 y no necesita conexión para tocar, grabar, guardar o exportar.

[**▶ Probar en el navegador**](https://m3nt41.github.io/Aether-synth-m3nt41/). Pulsa **Activar sonido** y toca con el teclado de tu PC o con las teclas en pantalla. La demo incluye los 15 presets de fábrica, las perillas y los efectos del sintetizador.

![AETHER SYNTH en Windows con el preset Celestial Drift, la Loop Station y el teclado](docs/aether-synth-windows.png)

La [wiki de uso](docs/wiki.md) explica los atajos, el diseño de sonidos y la grabación de loops.

AETHER SYNTH se distribuye bajo la [licencia MIT](LICENSE).

## Descargar para Windows

- [Portable v0.1.1](https://github.com/m3nt41/Aether-synth-m3nt41/releases/download/v0.1.1/Aether-Synth-0.1.1-x64.exe). Descarga el `.exe` y ábrelo directamente.
- [Instalador v0.1.1](https://github.com/m3nt41/Aether-synth-m3nt41/releases/download/v0.1.1/Aether-Synth-0.1.1-x64-setup.exe). Instala la app y crea un acceso en el menú Inicio.

Ambas opciones necesitan [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section), normalmente incluido en Windows 11. Rust, Node.js y MSVC solo hacen falta para compilar el código. Los ejecutables de esta release están sin firma digital y [Microsoft Defender SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) puede mostrar un aviso de reputación.

## Tocar y grabar

- Toca con **A S D F G H J K L** y usa **W E T Y U O P** para los sostenidos. **Z / X** baja o sube la octava. **Espacio** alterna reproducción y detención. Mantén **C** para usar el pedal de sustain. La asignación usa posiciones físicas y admite teclados españoles e ingleses.
- Escoge un preset y modifica sus osciladores, envolvente, modulación y efectos. El signo **+** guarda el sonido actual en la biblioteca local.
- Selecciona una capa para indicar dónde grabar. Durante la reproducción puedes tocar, cambiar de preset y mover las perillas del instrumento en vivo mientras los loops conservan su sonido. **Tocar en vivo** quita la selección y, si hay una toma activa, la finaliza.
- Ajusta los compases, la entrada y la rejilla. **Notas** reemplaza la toma de eventos y **Overdub** añade notas y movimientos de parámetros hasta pulsar **Finalizar**. **Audio directo** captura el sonido del instrumento en vivo con sus efectos y, si se activó la entrada en Audio / MIDI, también el dispositivo de captura predeterminado.
- Si ya suena un loop, **Grabar** vuelve al inicio y hace la cuenta de entrada configurada. Desde **Tocar en vivo**, una toma nueva usa la primera capa libre. Las notas se dibujan mientras tocas y **Detener** guarda la toma y conserva las capas anteriores. Pasa la rueda sobre **BPM** para ajustar el tempo.
- **Guardar** conserva el proyecto en JSON versionado. **Exportar WAV** renderiza la mezcla o una pista a 48 kHz y 24 bits estéreo. Propone el primer nombre libre, desde `Aether.wav`. El render conserva **Freeze** durante los compases exportados y lo libera al comenzar la cola.

## Compilar en Windows

Requisitos de desarrollo: Rust estable para `x86_64-pc-windows-msvc`, MSVC con Windows SDK, Node.js LTS compatible con Vite y WebView2 Runtime. Ejecuta estos comandos desde una Developer PowerShell con Rust disponible en el PATH.

```powershell
npm.cmd ci
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
npm.cmd run tauri -- build --bundles nsis
```

La primera compilación descarga dependencias de Cargo, npm y el empaquetador NSIS. El ejecutable portable y el instalador se generan en `target/release` y `target/release/bundle/nsis`. El instalador es sin conexión cuando Windows ya dispone de WebView2.

Para compilar la demo web tras `npm ci`, añade el objetivo con `rustup target add wasm32-unknown-unknown` y ejecuta `npm run build:web`. GitHub Pages publica el contenido de `dist-web`.

## Verificación de audio

```powershell
cargo run --release --locked -p aether-engine --example soak -- 180
Start-Process -FilePath .\target\release\aether-synth.exe -ArgumentList '--diagnose','.\wasapi.json' -Wait -PassThru -WindowStyle Hidden
Start-Process -FilePath .\target\release\aether-synth.exe -ArgumentList '--diagnose-load','.\wasapi-32.json','30' -Wait -PassThru -WindowStyle Hidden
```

El primer diagnóstico reproduce un acorde en la salida predeterminada. El segundo reproduce ocho pistas hasta alcanzar 32 voces. Después de la duración puedes indicar el búfer que se solicita al dispositivo. Ambos miden señal, latencia estimada y carga. Las métricas separan el tiempo fuera del presupuesto del callback de las pausas al recibir callbacks. CPAL no expone un contador universal de interrupciones físicas. La escucha en los altavoces o auriculares y la prueba de un controlador MIDI requieren ese hardware.

El panel **Audio / MIDI** permite solicitar 44,1 o 48 kHz, otras tasas anunciadas y tamaños de búfer admitidos. La salida predeterminada suele ser la opción más compatible. La duración máxima de audio por pista es de 1.152.000 muestras estéreo, equivalente a 24 segundos a 48 kHz. La grabación por eventos admite hasta 2048 notas y 2048 cambios de automatización por pista.
