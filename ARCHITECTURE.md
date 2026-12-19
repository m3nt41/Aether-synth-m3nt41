# Arquitectura

- `aether-engine` contiene síntesis, efectos, secuenciador y modelo de proyecto. Procesa audio estéreo f32 por muestra. El transporte cuenta beats con la frecuencia de muestreo y comparte el reloj entre las pistas.
- El motor dispone de un bus de interpretación y ocho buses de pista. Cada bus conserva parámetros, voces y efectos. El límite global de 16 o 32 voces prioriza la interpretación en vivo. Los osciladores discontinuos usan PolyBLEP y el triángulo usa PolyBLAMP para suavizar sus esquinas.
- `src-tauri` aloja el dispositivo CPAL. En Windows utiliza WASAPI. El escritorio envía comandos mediante colas SPSC acotadas y recibe instantáneas por otra cola. Las voces, eventos, colas de efectos y grabaciones tienen memoria reservada. Se copian los clips de audio en bloques acotados. Los mensajes MIDI tienen su propia cola.
- React dibuja el instrumento con la telemetría de audio. La interfaz no participa en la síntesis ni en la temporización musical.
- Los trabajadores de persistencia y exportación procesan JSON y WAV fuera del callback. Al cargar un proyecto se prepara otro motor en el trabajador y se intercambia un puntero en el hilo de audio. El render offline reutiliza el motor y prolonga la salida para conservar las colas.

## Límites y riesgos

El almacenamiento de loops, la polifonía y los comandos procesados por bloque se acotan para evitar picos de trabajo. La saturación y el limitador protegen la salida. El contador de bloques tardíos mide plazos del callback y retrasos observados. WASAPI compartido y el dispositivo determinan el tamaño real del bloque y la latencia de salida.

La reproducción de clips de audio ajusta su velocidad al BPM. Las notas grabadas por eventos conservan su afinación al cambiar el tempo. El máximo de audio por clip es de 1.152.000 muestras estéreo.

Tauri en Windows usa MSVC y WebView2. La primera compilación del instalador NSIS puede requerir descargar módulos del empaquetador. Los artefactos de Windows se ejecutan sin conexión con WebView2 instalado.
