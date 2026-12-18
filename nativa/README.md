# Notas para Windows 10 x64

El acceso directo «Notas» abre %LOCALAPPDATA%\Programs\NotasRust\Notas.exe. La aplicación usa Rust, egui, OpenGL, Segoe UI y servicios nativos de Windows. La transparencia depende del compositor y del controlador de gráficos. Las islas usan un shader que lee el contenido desplazado y reutiliza su textura.

## Datos

La biblioteca nativa está en %LOCALAPPDATA%\NotasNativa. Para respaldarla, cierra la aplicación y copia biblioteca.json, anterior.json y la carpeta Adjuntos. Las notas normales se guardan en claro. Los archivos que abras como documentos son originales y Ctrl + S los modifica.

La opción «Importar notas anteriores» del menú de la izquierda lee la biblioteca anterior y añade copias bajo Importadas. Se conservan las carpetas normales, identificadores, fechas, fijación, historial, tablas compatibles y referencias a los archivos locales disponibles. Los registros protegidos conservan el cifrado. Se incluyen las notas de la papelera y las reglas de carpetas inteligentes. Se omiten las notas que ya tengan el mismo identificador. La importación no vuelve a sincronizar cambios posteriores. HTML complejo, imágenes incrustadas en base64, enlaces antiguos y multimedia pueden perder detalles. No borres la biblioteca anterior después de importar.

## Edición

- El círculo de una tarea tiene su propia zona de clic. El puntero cambia a mano y el texto queda a 12 píxeles lógicos del círculo al 100 %. Para seguir escribiendo, pulsa el texto.
- El menú Aa incluye cita, sangría y quitar formato. En el menú de tres puntos puedes elegir apariencia, zoom y protección. Imprimir está en Exportar.
- Ctrl + N crea una nota. Ctrl + F busca. Ctrl + Mayús + F alterna la concentración. Ctrl + rueda y Ctrl + 0 ajustan o restablecen el zoom.
- Aa y el menú contextual dan acceso a estilos. Ctrl + B, I o U aplican negrita, cursiva y subrayado. Sin selección permiten elegir el estilo de la siguiente escritura. Ctrl + Z y Ctrl + Y deshacen y rehacen cambios de la sesión de edición. El historial conserva versiones anteriores.
- Pasa el ratón por un encabezado para ver la flecha de plegado. El contenido se expande al volver a escribir. Escribe [] seguido de espacio para una tarea, * o - para una viñeta, y 1. para una lista numerada. Intro continúa la lista o sale de una fila vacía.
- Ctrl + K o >> abre el selector de enlaces. Ctrl + clic sigue el enlace. Las tarjetas de sitio se crean localmente con el dominio y la URL. No solicitan metadatos externos.
- El botón de tabla inserta una tabla después del párrafo actual. En una celda usa el mismo botón o el clic derecho para añadir, eliminar, mover, ordenar o alternar la cabecera. Tab y Mayús + Tab recorren las celdas. Tab al final crea una fila.
- Arrastra archivos al editor para adjuntarlos. Arrástralos fuera del editor o usa Ctrl + O para abrir documentos. Se admiten hasta 64 MiB por adjunto y 8 MiB en texto editable. Ctrl + V y «Pegar» leen el HTML del portapapeles. Se conservan encabezados, negrita, cursiva, subrayado, tachado, resaltado, enlaces web, listas y tablas simples. Ctrl + clic abre enlaces. Ctrl + Mayús + V permite pegar texto plano. El contenido HTML de más de 3 MB o con tablas de más de 500 filas, 32 columnas o 4096 celdas en total usa el texto alternativo disponible. También se admiten citas, listas anidadas, colores, superíndices, subíndices, selectores de clase, ID, atributos y relaciones entre elementos y celdas combinadas. Las combinaciones se conservan al exportar HTML. Reordenar filas o columnas separa las celdas combinadas de esa tabla. Las celdas se editan como texto simple. Se admiten imágenes incrustadas en base64 en notas sin protección, hasta 32 por pegado y 16 megapíxeles por imagen. Las imágenes remotas no se descargan. Las páginas con CSS avanzado o multimedia pueden diferir del original.
- El dibujo tiene paleta, grosor, borrador, deshacer y rehacer. Al insertar una grabación PCM de 16 bits se intenta comprimir sin pérdidas en FLAC. Si el formato de captura es distinto o no se reduce el tamaño se conserva WAV. El reloj excluye las pausas. Insertar adjunta el archivo y Escape o Cancelar lo descartan. El reproductor tiene pausa, búsqueda y contador dentro de la nota. Media Foundation muestra vídeo en la propia ventana cuando el área es visible. Si Windows no admite FLAC, M4A, Ogg o WebM, se intenta recuperar la pista de audio estéreo o mono en Rust. Este modo alternativo utiliza un WAV temporal de hasta 256 MiB. El vídeo y algunos formatos de audio dependen de los códecs instalados. El visor PDF admite varias páginas.
- Ctrl + P abre el diálogo de impresión de Windows para el texto de una nota o archivo. «Exportar» produce texto plano o un HTML autónomo con tablas, imágenes, audio, vídeo y enlaces para descargar los demás adjuntos. El HTML se guarda sin cifrar. El navegador determina qué formatos puede reproducir.

Las seis marcas junto a cada bloque permiten arrastrar una imagen, tabla, tarjeta o adjunto a otro párrafo. Para ajustar el ancho de una imagen, arrastra desde su esquina inferior derecha. Haz doble clic en el control para restaurar el tamaño inicial.

## Organización y privacidad

Arrastra notas sobre carpetas o etiquetas. Arrastra una carpeta sobre otra para anidarla o sobre Todas las notas para subirla al nivel principal. Ctrl + clic combina etiquetas. Una carpeta inteligente interpreta espacios como Y y | como O. Admite #etiqueta, palabras, carpeta:Viajes, días:7, creada:7, hoy, tareas, pendientes, tablas, enlaces, sin-etiqueta, fijadas, adjuntos, imágenes, pdf, audio y bloqueadas.

Una nota sin adjuntos externos se puede proteger con contraseña. Al desbloquear, el editor habitual permite trabajar con formato, tablas e historial. Los cambios se cifran antes de escribir en la biblioteca. Pulsa Esc, usa el candado o cambia de nota para bloquear de nuevo. El menú de tres puntos permite quitar la contraseña. Los adjuntos, el dibujo y la grabación quedan desactivados en notas protegidas. Si exportas, imprimes o copias al portapapeles, el contenido sale en claro. Los metadatos de organización siguen visibles. No hay recuperación de contraseña. El bloqueo no modifica copias ya exportadas.

Para sincronización manual elige una carpeta compartida entre instalaciones de Notas y usa la misma contraseña. El archivo Biblioteca-NotasNativa.cifrada tiene formato propio. Espera a que se propaguen los cambios. Las ediciones simultáneas de texto generan una copia con #conflicto. Si hay dos versiones cifradas se conservan ambas con su contraseña. Las carpetas en conflicto reciben otro identificador y el sufijo «(conflicto)». Pueden reaparecer carpetas eliminadas. Haz una copia cifrada antes de sincronizar. Restaurar una copia añade identificadores ausentes.

## Archivos

Ctrl + Tab cambia de pestaña, Ctrl + W cierra, Esc vuelve a la biblioteca, Ctrl + Mayús + S guarda como, Ctrl + H reemplaza y Ctrl + G salta a una línea. F3 y Mayús + F3 recorren las coincidencias con la búsqueda abierta. «Crear nota» genera una copia. El guardado compara la huella del archivo para detectar cambios externos.

## Validación

Ejecuta estos comandos desde esta carpeta con Rust MSVC x64 y Windows SDK.

```powershell
cargo fmt --check
cargo clippy --release --locked --no-deps
cargo test --release --locked
cargo test --release --locked measure_ui -- --ignored --nocapture
cargo build --release --locked
```

La medición measure_ui ejecuta 8 fotogramas de calentamiento y 120 con movimientos de puntero, una ventana de 1350 × 800 y 509 notas sintéticas. Mide preparación de interfaz en CPU. Excluye la presentación de Windows, la GPU, el disco y la escritura de texto. La prueba PDF necesita el documento de dos páginas de .tools. El ejecutable acepta --prueba y los modos claro, formato, mas, tabla, archivos, scroll, html, css, protegida, audio, audioclaro, pausa, sinmicro, multimedia, reproductor, rendimiento o reposo para pruebas con biblioteca temporal.

Quedan diferencias con la edición anterior en menús, tipografía, interpolación y selección de texto. Las tablas y adjuntos se anclan al final del párrafo. Los filtros y la sincronización usan el formato nativo. El bloqueo y desbloqueo, la apertura de archivos, la compresión, la exportación HTML y las operaciones de biblioteca tienen tareas en segundo plano. Durante las operaciones exclusivas se muestra un indicador y se suspende la edición. Copiar una biblioteca grande en memoria o inicializar un códec puede generar una pausa.


## Renderizado y estilos importados

La compilación usa la copia local de epaint 0.31.1 en vendor/epaint, con licencia MIT y cambios en font.rs, fonts.rs y text_layout.rs. La biblioteca local raster genera máscaras con DirectWrite y las guarda en la textura de fuentes de egui con cuatro posiciones horizontales por píxel. Las fuentes incompatibles conservan el renderizado de reserva. La caché puede ocupar más memoria al combinar varios tamaños y familias. Para comprobar el acceso a DirectWrite ejecuta `cargo test --release --locked -p nota-raster`.

El pegado resuelve selectores, orden de declaración, especificidad, !important, variables heredadas y cálculos sencillos de longitud. Conserva los estilos compatibles como rangos editables. Incluye alineación, tamaño, interlineado, espaciado, colores RGB y HSL con transparencia, Georgia, Arial y monoespaciado. Las hojas externas, fuentes remotas, diseños de página como flex y grid, pseudoelementos y consultas de medios quedan fuera del editor. Se limitan la complejidad de las reglas y el trabajo de selección al pegar.

La comparación usa Referencia.png y Prueba.png a 1350 × 800. Las horas y los metadatos de demostración dependen del momento de la captura. La prueba measure_ui mide la interfaz tras calentar las cachés. El arranque, la creación de glifos nuevos y la importación de HTML requieren trabajo adicional.


## Migración y pruebas de rendimiento

La importación lee la biblioteca anterior y mantiene su archivo intacto. Incluye la papelera, la fecha de creación y los filtros inteligentes con sus combinaciones Y y O. Si ya hay una carpeta con el mismo nombre bajo la misma ruta de Importadas, se reutiliza. No se sobrescriben notas con identificadores existentes. Las carpetas inteligentes importadas pueden incluir referencias internas a carpetas y texto codificado.

Ejecuta `Notas.exe --prueba rendimiento` desde una carpeta con permisos de escritura para generar `rendimiento.txt`. Se mide desde la entrada en run hasta la primera actualización. Después de 20 fotogramas de calentamiento se registra el intervalo entre actualizaciones durante el desplazamiento y el tiempo del dibujo OpenGL con GL_TIME_ELAPSED. La consulta sincroniza la GPU en esta prueba. Los tiempos no representan la latencia hasta el monitor.

El modo `--prueba reproductor` usa una señal sintética, silencia el reproductor antes de iniciarlo y anota el avance en `reproductor.txt`. Los modos de prueba de grabación tampoco utilizan el micrófono.


## Desplazamiento de documentos largos

El editor de notas y el de archivos preparan la geometría de dibujo de las filas visibles y de una franja adicional por encima y por debajo. Mantienen las coordenadas del texto completo para la navegación, la selección y la edición. Al cambiar el ancho, el zoom o el texto se vuelve a calcular la distribución del documento. Por eso el coste de edición y la memoria todavía dependen de su longitud.

La rueda ajusta el ritmo a los Hz de la pantalla en la que está la ventana. Si Windows no proporciona una frecuencia válida usa 60 Hz. Ejecuta `Notas.exe --prueba rueda` para generar `rueda.txt` con una biblioteca temporal, una nota ampliada en 9.000 líneas y 60 eventos sintéticos de 40 puntos en 1,5 segundos. El resultado esperado son 2.400 puntos de desplazamiento. La mediana y el percentil 95 corresponden al intervalo entre actualizaciones de la interfaz durante el movimiento. La frecuencia del monitor y la carga del equipo afectan al resultado.
