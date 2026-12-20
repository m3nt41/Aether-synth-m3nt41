# Guía de AETHER SYNTH

## Toca desde el navegador

Abre la [demo web](https://m3nt41.github.io/Aether-synth-m3nt41/), elige un preset y pulsa **Activar sonido**. Puedes tocar con las teclas de tu PC o con el piano en pantalla. **Z / X** cambia la octava y **C** usa el pedal momentáneo. Las perillas se restablecen con doble clic o su botón **↶**. Para grabar loops, guardar proyectos o exportar WAV, usa la edición de Windows.

## Toca tu primer sonido

1. Abre el portable o instala AETHER SYNTH desde la [release para Windows](https://github.com/m3nt41/Aether-synth-m3nt41/releases/latest). La aplicación usa WebView2 y funciona sin conexión una vez instalado.
2. Elige **Tocar en vivo**, selecciona **Celestial Drift** en **Presets** y toca con **A**, **S** y **D**.
3. Si no oyes señal, abre **Audio / MIDI**, elige tu salida y aplica el cambio. Revisa **Master** y los medidores **L/R** en **Salida**.

| Control | Qué hace |
| --- | --- |
| **A S D F G H J K L** | Toca notas. Las teclas blancas del teclado en pantalla muestran sus atajos. |
| **W E T Y U O P** | Toca sostenidos. |
| **Z / X** | Baja o sube una octava, respectivamente. Cada paso son doce semitonos. |
| **Espacio** | Alterna entre reproducir y detener. Si estás grabando, al detener se guarda la toma. |
| **C** | Mantiene las notas mientras pulsas la tecla. Suéltala para que las notas entren en su fase de salida. **Sustain · C** permite reasignar la tecla. |
| **Pedal** | Fija el sustain en pantalla. Si el pedal está encendido, púlsalo para soltarlo. |
| **Velocity, Escala, Tónica y Acordes** | Ajustan la intensidad, las notas disponibles y la interpretación en acordes. |
| **Pitch** | Flexiona la afinación hasta dos semitonos arriba o abajo. |
| **PANIC** | Silencia las voces y limpia las colas de efectos. |

El teclado de pantalla funciona con el ratón. Si las teclas físicas escriben en un campo en vez de tocar, haz clic en un área libre de la ventana y vuelve a probar.

El pedal retiene las notas después de soltar las teclas. **Sustain** en la envolvente ADSR ajusta el nivel de cada nota mientras se mantiene y se restablece con **↶** como las demás perillas. **Release** controla cuánto tarda el sonido en apagarse al soltar la nota o el pedal.

## Diseña un sonido

- **Síntesis** controla las ondas de los dos osciladores, el sub, el unison, la modulación FM, el filtro y la envolvente ADSR. Prueba una subida lenta con **Attack** y una cola larga con **Release**.
- **Modulación** reúne el LFO, el arpegio y el glide. **Legato** desliza las notas que se solapan. **Lineal** y **Exponencial** cambian la curva del deslizamiento.
- **Efectos** reúne reverb, delay, shimmer, chorus, phaser, saturación y trémolo. **Freeze** sostiene la reverberación, **Ping-pong** alterna el eco entre canales y **Bypass** aparta la cadena de efectos.
- **Onda** muestra la señal en el tiempo y **FFT** su espectro. Usa el botón **+** de **Presets** para guardar tu sonido en la biblioteca local.
- Haz doble clic sobre una perilla o pulsa su botón **↶** para recuperar el valor del preset activo. Se restablece solo ese parámetro. Por ejemplo, puedes recuperar **Velocidad LFO** y conservar tus cambios en el filtro.

## Graba y mezcla loops

1. Selecciona una de las ocho capas y configura su número de compases. La selección indica el destino de **Grabar**. Mientras suenan los loops, puedes tocar y probar presets y perillas en el **Instrumento en vivo**. Las capas grabadas conservan sus notas, automatización y sonido.
2. Ajusta **BPM**, el **Metrónomo** y la cuenta de **Entrada**. Puedes escribir el BPM o usar la rueda del ratón encima del control.
3. Elige un modo. **Notas** sustituye la toma de eventos cuando grabas notas nuevas. **Overdub** añade notas y movimientos de parámetros. **Audio directo** captura el sonido del instrumento en vivo, con su pitch bend y sus efectos. Si habilitas la entrada en **Audio / MIDI**, también captura la entrada predeterminada de Windows.
4. Elige **Libre** o una rejilla de **1/16**, **1/8** o **1/4**, y pulsa **Grabar**. Si ya suena un loop, vuelve al inicio y entra tras la cuenta configurada. La capa muestra en rosa las notas que vas tocando, incluidas las que mantienes pulsadas. En **Audio directo** muestra cuánto del clip se ha capturado. Al completar el ciclo en **Notas** o **Audio directo**, la toma se guarda, el instrumento en vivo se silencia y los loops siguen sonando. En **Overdub**, pulsa **Finalizar**.
5. Usa **M** para silenciar una pista, **S** para escucharla en solo y sus deslizadores para ajustar volumen y panorama. **Deshacer toma** recupera la toma anterior.

La captura permite hasta 24 segundos por pista a 48 kHz. Los clips de audio cambian su velocidad al variar el BPM. Las notas grabadas conservan su afinación.

Al grabar **Notas** u **Overdub** en una capa libre, la toma adopta el instrumento que estabas tocando en vivo. Si eliges una capa con contenido, la toma usa el sonido de esa capa. Los movimientos de perillas se registran como automatización cuando ya empezó la toma. Pulsa **Tocar en vivo** durante una grabación para finalizarla y seguir tocando sobre los loops. Si vuelves a pulsar **Grabar** sin una capa seleccionada, se usa la primera libre.

| Botón | Qué ocurre |
| --- | --- |
| **▶ Reproducir** | Inicia los loops desde el comienzo. |
| **Finalizar** | Durante la entrada cancela la cuenta. Una vez iniciada la toma, la guarda y corta las notas y efectos en vivo mientras siguen los loops. |
| **■ Detener** | Guarda la toma activa y conserva las capas previas. Silencia los loops y sus colas con un fundido breve y vuelve al inicio. |
| **PANIC** | Detiene y silencia de inmediato, incluso con **Freeze** o sustain activados. |

## Guarda, exporta y conecta MIDI

- Usa **Guardar** para conservar un proyecto editable y **Abrir** para recuperarlo.
- En **Exportar WAV**, elige mezcla completa o una pista y el número de compases. Los clips de notas se vuelven a sintetizar con su preset y automatización. Los clips de **Audio directo** usan las muestras capturadas. El WAV se guarda en estéreo a 48 kHz y 24 bits. Las colas de efectos de las notas pueden alargarlo más allá de los compases elegidos.
- **Elegir destino** propone el primer nombre libre, desde `Aether.wav` y luego `Aether(1).wav`, `Aether(2).wav`, etc. En Windows abre el Escritorio la primera vez y luego usa la última carpeta elegida durante la sesión. Al confirmar, la interfaz indica que está renderizando y muestra **WAV guardado** con el nombre del archivo al terminar.
- Selecciona un controlador en **Audio / MIDI → Entrada MIDI**. Desde ese panel también puedes elegir salida, frecuencia, búfer y **16 o 32 voces**. El dispositivo puede entregar un bloque distinto del solicitado. Pasa el puntero sobre el indicador WASAPI para ver el tamaño real. Si oyes cortes, prueba un búfer mayor o reduce la polifonía a 16 voces.
