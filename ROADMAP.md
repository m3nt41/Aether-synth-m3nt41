# ROADMAP

- [x] Workspace Rust y compilación comprobada con MSVC. Motor DSP y teclado físico/virtual.
- [x] Tres modos de filtro, LFO, glide, unison, detune, efectos y 15 presets originales.
- [x] Ocho pistas, reloj por muestras, grabación, overdub, metrónomo, cuantización, mezcla y undo.
- [x] Interfaz Tauri con controles del instrumento, ADSR, osciloscopio, FFT y timeline derivados del motor.
- [x] Shimmer, Freeze, FM, arpegio, automatización, loops de audio, MIDI, proyectos y WAV.
- [ ] Auditoría final, resultado de prueba prolongada, verificación WASAPI y publicación de release Windows.

## Verificaciones registradas

- WebView2 y Node 24 estaban instalados. Rust estable, rustfmt y clippy quedaron en `.toolchain` sin cambios en el PATH global. Se instalaron MSVC x64 y Windows SDK a partir del instalador oficial firmado de Microsoft, con componentes acotados.
- El build TypeScript/Vite y `cargo check --workspace` pasaron.
- Pasaron ocho pruebas iniciales de integración del motor, incluidas frecuencia de salida, ADSR, voces, reloj, overdub, captura, presets y render WAV. La auditoría está ejecutando de nuevo la batería sobre la versión que se empaquetará.
- Confirmado repositorio remoto privado indicado por el usuario. El workspace partió vacío y se configuró `origin`.

## Pendiente de hardware

Validar escucha y sensaciones de respuesta en los altavoces o auriculares del Lenovo. Verificar captura y conexión de un controlador MIDI físico cuando estén disponibles. La CPU y latencia del callback se registran por separado de la carga del render offline.
