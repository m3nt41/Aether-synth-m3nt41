# Arquitectura

- `aether-engine` contiene síntesis, efectos, secuenciador y modelo de proyecto independiente. Procesa audio estéreo f32 por muestra. El transporte mide los beats a partir de la frecuencia de muestreo y comparte su reloj entre las pistas.
- El motor dispone de un bus de interpretación y ocho buses de pista. Cada bus conserva parámetros, voces y efectos. El proyecto guarda instrumentos, eventos, automatización y mezclador.
- `src-tauri` aloja el dispositivo CPAL. En Windows utiliza WASAPI. El escritorio envía comandos cortos mediante una cola SPSC acotada y recibe capturas por otra cola. Se preasignan voces, eventos, memoria de efectos y audio de loops.
- React dibuja el instrumento con la telemetría de audio. La interfaz no participa en la síntesis ni en la temporización musical.
- La persistencia y Hound trabajan fuera del hilo del dispositivo. El render offline reutiliza el motor y prolonga la salida para conservar las colas.

## Límites y riesgos

El almacenamiento de loops, la polifonía y la cantidad de comandos procesados por bloque se acotan para evitar picos de trabajo. La saturación y el limitador protegen la salida. Los presets deben evaluarse auditivamente en un dispositivo WASAPI. Tauri en Windows requiere MSVC y WebView2. El instalador NSIS también puede requerir descargas de herramientas en la primera compilación.
