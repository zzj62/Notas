# Notas

Aplicación de escritorio para escribir, organizar notas y editar archivos de texto en Windows 10 y 11 de 64 bits. Está desarrollada en Rust con egui, DirectWrite y OpenGL. Funciona sin conexión y sin WebView2.

**[Descargar el instalador para Windows x64](https://github.com/zzj62/Notas/releases/latest)** · [Guía de uso](nativa/README.md) · [Historial de versiones](https://github.com/zzj62/Notas/releases)

![Notas en modo oscuro con una biblioteca de ejemplo y una lista de tareas](docs/notas.png)

## Instalación

1. Descarga el archivo `Notas-Setup-0.1.1-x64.exe` de la página de versiones. El instalador no tiene firma digital. Puedes comparar el resultado de `Get-FileHash .\Notas-Setup-0.1.1-x64.exe` con el archivo `SHA256SUMS.txt` de la misma versión.
2. Cierra Notas si ya está en ejecución. Instala la aplicación para tu cuenta de Windows.
3. Abre **Notas** desde Inicio. También puedes usar **Abrir con** o **Enviar a** en el Explorador. El instalador conserva tus aplicaciones predeterminadas.

La interfaz está en español. Los efectos de transparencia dependen de la configuración de Windows y del controlador gráfico.

## Primeros pasos

| Atajo | Acción |
| --- | --- |
| Ctrl + N | Crear una nota o un archivo de texto |
| Ctrl + O | Abrir archivos |
| Ctrl + F | Buscar |
| Ctrl + K | Insertar un enlace a una nota o una página web |
| Ctrl + rueda | Ajustar el zoom |
| Ctrl + Mayús + F | Alternar el modo de concentración |

Organiza la biblioteca con carpetas, etiquetas y filtros. Añade listas de tareas, tablas, imágenes, dibujos o grabaciones. Al abrir un archivo del disco, **Ctrl + S modifica el original**. La opción **Crear nota** genera una copia independiente.

## Datos locales

Las notas normales se guardan en claro en `%LOCALAPPDATA%\NotasNativa`. Para hacer una copia de seguridad, cierra la aplicación y copia esa carpeta completa. La desinstalación conserva la biblioteca. Si usabas la edición anterior, puedes importar sus datos con **Importar notas anteriores**.

## Compilación

Necesitas Rust estable para Windows x64 con el entorno MSVC, las herramientas de compilación de Visual Studio para C++ y el SDK de Windows. Desde la raíz del proyecto ejecuta en PowerShell

```powershell
cargo test --manifest-path nativa/Cargo.toml --release --locked
cargo build --manifest-path nativa/Cargo.toml --release --locked
.\nativa\target\release\Notas.exe
```

Para generar el instalador con Inno Setup 6 y el archivo de comprobación SHA-256, ejecuta el siguiente comando. Ajusta la ruta al compilador si es necesario.

```powershell
.\installer\build.ps1 -Compiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

El resultado aparece en `dist`. El script alternativo `windows.ps1 -Build` instala directamente una compilación de desarrollo en el perfil actual. Para uso habitual se recomienda el instalador.

## Licencias

El código propio se publica sin una licencia de uso adicional. Las dependencias mantienen sus licencias respectivas. Consulta los [avisos de terceros](THIRD-PARTY-NOTICES.txt) y la [licencia de epaint](nativa/vendor/epaint/LICENSE-MIT).
