# ROADMAP

- [x] Workspace Rust, síntesis polifónica, DSP y teclados físico y virtual.
- [x] Filtros, LFO, glide, unison, detune, efectos y 15 presets de fábrica.
- [x] Ocho pistas, reloj por muestras, grabación, overdub, metrónomo, cuantización, mezcla y undo.
- [x] Interfaz Tauri con controles, ADSR, osciloscopio, FFT y timeline derivados del motor.
- [x] Shimmer, Freeze, FM, arpegio, automatización, loops de audio, MIDI, proyectos y WAV.
- [x] Auditoría, compilación release y empaquetado NSIS de Windows x64. Los artefactos corresponden a la etiqueta `v0.1.0`.

## Pruebas y auditoría

- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y el build TypeScript/Vite pasaron. Diez pruebas cubren frecuencia a 44,1/48 kHz, ADSR, voces y sustain, duración entre ciclos, cambio de BPM, overdub, cuantización, automatización, captura, presets, WAV, persistencia y mensajes MIDI.
- Se verificaron en la ventana de Windows la selección de presets, la resolución de cuantización y una toma overdub desde el teclado virtual. Tras añadir la lectura alternativa de caracteres y la captura de eventos de teclado se verificó una segunda toma con la tecla A desde Windows.
- Carga offline de 180 s con ocho pistas y 32 voces a 48 kHz. La primera medición consumió 77,04 s de pared. Tras optimizar las ondas, los filtros y el delay, dos ejecuciones consumieron 39,54 y 39,69 s (aproximadamente 22 % del presupuesto medio). El pico de salida fue 0,78103 y todas las muestras fueron finitas. En bloques de 256 muestras hubo 1 y 5 plazos excedidos, con picos de 8,70 y 11,15 ms respectivamente.
- Diagnóstico de ocho segundos con un acorde de tres notas en Realtek mediante WASAPI. A 48 kHz y 480 muestras se midieron 10,0 ms de latencia estimada, 5,78 % de carga máxima suavizada y 1,09 ms de callback máximo, con cero bloques tardíos y cero errores del dispositivo.
- Una medición de la ventana abrió un proceso nativo de 45,1 MiB de conjunto de trabajo. La suma de los conjuntos de trabajo de seis procesos WebView2 fue 437,8 MiB, con páginas compartidas contadas por proceso.

## Entorno y hardware

WebView2 y Node 24 estaban presentes. Se instaló Rust estable en `.toolchain` sin cambiar el PATH global, y MSVC x64 con Windows SDK desde el instalador oficial firmado de Microsoft. Tauri verificó los hashes de las herramientas descargadas de NSIS.

Queda pendiente la evaluación auditiva de los presets y la prueba con un controlador MIDI o micrófono conectado. El binario se comprueba directamente en Windows. Se genera el instalador NSIS sin ejecutarlo en la máquina de desarrollo.
