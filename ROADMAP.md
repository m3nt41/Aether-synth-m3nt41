# ROADMAP

El código y la documentación del proyecto se publican bajo la [licencia MIT](LICENSE).

- [x] Workspace Rust, síntesis polifónica, DSP y teclados físico y virtual.
- [x] Filtros, LFO, glide, unison, detune, efectos y 15 presets de fábrica.
- [x] Ocho pistas, reloj por muestras, grabación, overdub, metrónomo, cuantización, mezcla y undo.
- [x] Interfaz Tauri con controles, ADSR, osciloscopio, FFT y timeline derivados del motor.
- [x] Shimmer, Freeze, FM, arpegio, automatización, loops de audio, MIDI, proyectos y WAV.
- [x] Auditoría, compilación release y empaquetado NSIS de Windows x64.

## Pruebas y auditoría

- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y el build TypeScript/Vite pasaron. Diez pruebas cubren frecuencia a 44,1/48 kHz, ADSR, voces y sustain, duración entre ciclos, cambio de BPM, overdub, cuantización, automatización, captura, presets, WAV, persistencia y mensajes MIDI.
- Se verificaron en la ventana de Windows la selección de presets, la resolución de cuantización y una toma overdub desde el teclado virtual. Tras añadir la lectura alternativa de caracteres y la captura de eventos de teclado se verificó una segunda toma con la tecla A desde Windows.
- Carga offline de 180 s con ocho pistas y 32 voces a 48 kHz. La primera medición consumió 77,04 s de pared. Tras optimizar las ondas, los filtros y el delay, dos ejecuciones consumieron 39,54 y 39,69 s (aproximadamente 22 % del presupuesto medio). El pico de salida fue 0,78103 y todas las muestras fueron finitas. En bloques de 256 muestras hubo 1 y 5 plazos excedidos, con picos de 8,70 y 11,15 ms respectivamente.
- Diagnóstico de ocho segundos con un acorde de tres notas en Realtek mediante WASAPI. A 48 kHz y 480 muestras se midieron 10,0 ms de latencia estimada, 5,78 % de carga máxima suavizada y 1,09 ms de callback máximo, con cero bloques tardíos y cero errores del dispositivo.
- Una medición de la ventana abrió un proceso nativo de 45,1 MiB de conjunto de trabajo. La suma de los conjuntos de trabajo de seis procesos WebView2 fue 437,8 MiB, con páginas compartidas contadas por proceso.

## Entorno y hardware

WebView2 y Node 24 estaban presentes. Se instaló Rust estable en `.toolchain` sin cambiar el PATH global, y MSVC x64 con Windows SDK desde el instalador oficial firmado de Microsoft. Tauri verificó los hashes de las herramientas descargadas de NSIS.

- [ ] Evaluar de oído los 15 presets de fábrica.
- [ ] Probar la interpretación y el pedal con un controlador MIDI físico.
- [ ] Verificar la captura de loops con un micrófono conectado.

## Seguimiento en Windows

- El instalador publicado v0.1.0 superó instalación silenciosa para el usuario actual, registro de la versión, apertura de la ventana principal y desinstalación en un destino temporal. Se verificó que quedaron retirados el ejecutable y el registro de prueba.
- El ejecutable instalado reprodujo el diagnóstico por WASAPI a 48 kHz con 480 muestras, cero callbacks tardíos y cero errores del dispositivo. Frente al portable publicado, los únicos tres bytes distintos correspondían a la marca del tipo de paquete de Tauri.
- El secuenciador vuelve a consultar cada pista al llegar su próximo evento o el límite del loop. El sintetizador reutiliza los coeficientes de unison mientras sus controles permanecen estables. La telemetría distingue entre proceso fuera del presupuesto y pausas entre callbacks.
- La compilación actual alcanzó 32 voces en ocho pistas por WASAPI a 48 kHz. Con el búfer predeterminado, 4001 callbacks en 40 s tuvieron un pico de 4,25 ms sobre un presupuesto de 10 ms. Al solicitar 256 muestras, el dispositivo mantuvo bloques de 480 muestras. En esa prueba de 30 s, 3001 callbacks tuvieron un pico de 4,06 ms. Ambas mediciones acabaron con cero excesos de presupuesto, cero pausas detectadas y cero errores del dispositivo.
- En una comparación offline consecutiva de 180 s por ejecución y bloques de 256 muestras a 48 kHz, el binario previo tardó 38,93 s y tuvo un bloque por encima de 5,33 ms, con un máximo de 7,45 ms. Las dos ejecuciones optimizadas tardaron 38,33 y 38,61 s, con cero excesos y máximos de 2,66 y 2,21 ms. Ambas alcanzaron 32 voces y conservaron el pico observado de 0,78103.
- Pasaron formato, Clippy, las diez pruebas automatizadas y la compilación Release con TypeScript/Vite. La prueba de sincronización también verifica que una nota vuelve a dispararse en su siguiente ciclo tras cambiar el tempo.
- La [wiki de uso](docs/wiki.md) reúne atajos, síntesis, grabación, mezcla y exportación.

## Perillas y transporte

- Las perillas modificadas muestran **↶**. Ese botón y el doble clic recuperan el valor del preset activo en esa perilla. Los proyectos guardan los valores de referencia por instrumento para conservar el reset al reabrirlos.
- **Finalizar** guarda la toma y corta las notas y efectos en vivo mientras siguen los loops. **Detener** finaliza una toma activa, vuelve al inicio y corta la salida con un fundido de 5 ms. **PANIC** corta inmediatamente. La exportación WAV conserva el render de colas de efectos.
- En la ventana de Windows se verificó que ambos gestos restauraron **Velocidad LFO** a 1,74 Hz en **Dream Sequence**. Con sustain durante una grabación, **Detener** dejó cero voces y guardó una nota. Hay doce pruebas automatizadas, incluidas las de finalización, Freeze y persistencia del valor de referencia.

## Atajos y notas rápidas

- **Espacio** alterna reproducir y detener. El pedal momentáneo usa **C** por defecto, y **Pedal** fija o suelta el sustain en pantalla. Los controles de texto conservan el uso normal de Espacio. En Windows se verificó que Espacio detiene el loop, apaga el pedal y conserva el clip.
- Una pulsación en vivo conserva al menos 20 ms de ataque aunque la pulsación y la liberación lleguen en el mismo bloque de audio. Las tomas sin rejilla preservan esa duración mínima. Si se llena el registro con notas retenidas por el pedal, se recupera sitio de una nota anterior que ya soltó el intérprete.
- Las pruebas reproducen pulsaciones breves con **Astral Glide** y **Ghost Signal** sobre un loop, además de verificar la entrada de nuevas teclas tras 128 notas retenidas. En la ventana de Windows se verificó una nota en vivo con **Ghost Signal** encima de un clip grabado.

## Grabación e interfaz

- [x] **Conservar las tomas al detener.** Una toma vacía deja intacto el clip anterior. En modo de interpretación en vivo, **Grabar** utiliza la primera capa libre. La prueba del motor graba dos capas y detiene la segunda toma. En Windows, **Detener** conservó las cinco capas de un proyecto de prueba y la toma nueva de la sexta.
- [x] **Reiniciar desde el inicio al grabar.** Con un loop en marcha se vuelve al principio, se escucha la entrada configurada y arranca la toma alineada con las otras capas. El motor comprueba la entrada audible y la cancelación al pulsar dos veces durante la cuenta. **Finalizar** guarda una toma activa y mantiene la reproducción.
- [x] **Dibujar la toma en curso.** El motor verifica que el dibujo de una nota sostenida crece antes de guardar. Se vio una nota en rosa antes de detener la toma en Windows. En modo audio, la capa muestra la extensión capturada.
- [x] **Fijar la interfaz al área visible.** El teclado se mantiene visible y la Loop Station desplaza sus capas internamente si falta espacio. En la prueba de Windows, la rueda fuera de los paneles desplazables mantuvo fija toda la interfaz.
- [x] **Ajustar el BPM con la rueda.** En Windows, la rueda sobre el BPM cambió el tempo de 80 a 81. El gesto queda limitado a ese control.
- Pasaron formato, Clippy, 16 pruebas de Rust y la compilación TypeScript/Vite. La [wiki](docs/wiki.md) recoge el nuevo flujo.
- Se generaron el ejecutable Release y el instalador NSIS de Windows x64. El portable abrió y reprodujo un proyecto de cinco capas. El diagnóstico de 20 s a 48 kHz alcanzó 32 voces, con 2001 callbacks, un máximo de 4,42 ms de procesamiento sobre 10 ms y cero bloques fuera de presupuesto, pausas entre callbacks o errores del dispositivo.
- El README usa la captura original en PNG de 1917 × 1018 píxeles aportada por el usuario.

## Interpretación en vivo y protección de tomas

- Seleccionar una capa indica el destino de **Grabar**. Durante la reproducción, el teclado, los presets y las perillas usan el instrumento en vivo. La capa conserva su preset, sus notas y su automatización.
- Una grabación de notas en una capa libre adopta el sonido en vivo. En una capa ocupada, **Grabar** usa el sonido de esa capa. El motor ignora los cambios de automatización que lleguen durante la cuenta, después de finalizar o para una capa distinta. **Tocar en vivo** finaliza la toma y permite seguir tocando sobre los loops.
- Pasaron formato, Clippy, compilación TypeScript/Vite y 18 pruebas. Las nuevas regresiones verifican la interpretación sobre un loop sin modificar el clip y que iniciar una toma copia el instrumento en vivo únicamente a una capa libre.
- En la ventana de Windows se probó **Ghost Signal** sobre un loop con una capa **Celestial Drift** seleccionada, se cambió el corte y se guardó una copia. El archivo conservó las notas, los presets y la automatización de las ocho capas. Se verificó que **Grabar** tomó el sonido de la capa ocupada, que **Tocar en vivo** devolvió el sonido en vivo con los loops en marcha y que la sexta capa recibió **Ghost Signal** al grabar explícitamente.
- Se generaron el portable Release y el instalador NSIS x64. En Windows, el portable mantuvo 32 voces a 48 kHz en una prueba WASAPI de 20 s con 2001 callbacks, un máximo de 4,86 ms sobre 10 ms y cero bloques tardíos, pausas o errores del dispositivo.

## Release v0.1.1

- La [release para Windows x64](https://github.com/m3nt41/Aether-synth-m3nt41/releases/tag/v0.1.1) incluye el portable, el instalador NSIS y `SHA256SUMS.txt`.
- Se verificaron los metadatos de versión de ambos archivos, se extrajo el ejecutable del NSIS y pasaron las 18 pruebas automatizadas. El portable y el ejecutable extraído mantuvieron 32 voces a 48 kHz en WASAPI, con máximos de 4,29 y 5,01 ms sobre un presupuesto de 10 ms. Ninguno registró bloques fuera de presupuesto, pausas ni errores del dispositivo.

## Demo web

- La [demo de GitHub Pages](https://m3nt41.github.io/Aether-synth-m3nt41/) comparte el teclado y los controles de sonido con la edición de Windows. El motor Rust se compila a WebAssembly y genera audio estéreo a 48 kHz desde AudioWorklet con bloques preasignados. Incluye los 15 presets de fábrica y 16 voces.
- La comprobación del binario web verifica los 15 presets, el pedal, las pulsaciones breves y Panic. En Edge se verificaron la carga desde la ruta de un sitio de proyecto de GitHub Pages, la señal al pulsar **A**, el ajuste de una perilla y el silencio tras **Panic**. También se comprobó el ancho de la interfaz con un viewport móvil de 390 píxeles.
- Pasaron formato, Clippy nativo y WebAssembly, las 18 pruebas de Rust y las compilaciones de escritorio y web. GitHub Actions compila, ejecuta la comprobación web y publica en Pages.

## Fidelidad de las tomas y del WAV

- Al completar el ciclo de **Notas** o **Audio directo**, el motor guarda la toma y corta el instrumento en vivo con el mismo fundido de 5 ms que usa **Finalizar**. Una prueba confirma que una nota sostenida deja de oírse al terminar el ciclo cuando la pista está silenciada.
- El render WAV conserva **Freeze** durante los compases elegidos y deja decaer la reverberación al empezar la cola. Una toma de cuatro compases con tres notas de **Beyond Time**, a 80 BPM con entrada y rejilla de 1/16, conserva sus tres eventos. El PCM de los 12 segundos del loop coincide muestra a muestra con la reproducción del clip a 48 kHz.
- La interfaz identifica **Audio directo** para registrar la señal del instrumento y aclara que la cola puede ampliar la duración del WAV. Pasaron formato, Clippy, 20 pruebas del workspace y la compilación TypeScript/Vite. Se compiló el portable Release de Windows.

## Diálogo de exportación

- En Edge se verificó que **Contenido** se cierra al hacer clic a la izquierda del selector y sigue permitiendo elegir una pista con el teclado.
- Con respuestas simuladas del puente de escritorio se verificaron la cancelación al elegir el destino, el indicador durante el renderizado, la recuperación ante un error y la confirmación con el nombre del WAV tras guardarlo. Pasó la compilación TypeScript/Vite y se generó el portable Release de Windows.
- **Elegir destino** propone el primer nombre libre de la serie `Aether.wav`, `Aether(1).wav`, `Aether(2).wav` en la última carpeta elegida durante la sesión. La primera sugerencia usa el Escritorio de Windows. Se verificó el nombre libre con archivos y carpetas existentes y, en Edge con el puente simulado, que la sugerencia llega al diálogo Guardar. Pasaron formato, Clippy, 21 pruebas de Rust y la compilación TypeScript/Vite.

## Release v0.1.2

- El [paquete para Windows x64](https://github.com/m3nt41/Aether-synth-m3nt41/releases/tag/v0.1.2) reúne el portable, el instalador NSIS y `SHA256SUMS.txt`.
- El portable, el instalador y el ejecutable extraído del NSIS declaran la versión 0.1.2. Los dos ejecutables de la aplicación son x64 y coinciden byte a byte salvo por la marca NSIS. Pasaron formato, Clippy, las 21 pruebas de Rust y las compilaciones de escritorio y web. La comprobación web cubrió los 15 presets, sustain, pulsaciones breves y Panic.
- El portable y el ejecutable extraído completaron ocho segundos de diagnóstico por WASAPI a 48 kHz con 32 voces, señal de salida y cero callbacks tardíos o errores de dispositivo.
