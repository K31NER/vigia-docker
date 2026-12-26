<p align="center">
  <img src="assets/icono-vigia.png" width="112" alt="Logo de Vigía Docker">
</p>

<h1 align="center">Vigía Docker</h1>

<p align="center">Un notch flotante para Windows que vigila el disco de Docker Desktop y lo compacta al cerrar Docker.</p>

<p align="center"><a href="README.md">English</a> · <b>Español</b></p>

<p align="center">
  <a href="https://github.com/K31NER/vigia-docker/releases/latest"><img src="https://img.shields.io/github/v/release/K31NER/vigia-docker?style=flat" alt="Última versión"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-blue?style=flat" alt="Licencia MIT"></a>
  <a href="#requisitos"><img src="https://img.shields.io/badge/plataforma-Windows%2010%20%7C%2011-0078D4?style=flat" alt="Windows 10 y 11"></a>
  <a href="#compilar-desde-el-código"><img src="https://img.shields.io/badge/Rust-2024-DEA584?style=flat&logo=rust&logoColor=white" alt="Rust, edición 2024"></a>
</p>

Maneja Docker de forma visual sin abrir Docker Desktop, y evita que su disco crezca sin control: el disco virtual de Docker
en WSL (`docker_data.vhdx`) crece pero nunca se encoge solo.

La interfaz del programa está solo en español.

<p align="center">
  <img src="docs/capturas/nivel-3-tarjeta.png" width="760" alt="La tarjeta desplegada con el resumen: disco, RAM, CPU, botones de limpieza y la última compactación">
</p>

## Qué hace

- **Un notch arriba en el centro**, como el de una Mac, en tres niveles:
  1. **Pastilla**: solo el estado («Docker encendido»), o el aviso en rojo si pasas el tope.
  2. **Indicadores**: el disco frente a un tope (15 GB por defecto), más la RAM y la CPU de WSL. Vuelve sola a la pastilla
     al quitar el ratón (3 s por defecto, hasta 60 s, o desactivado).
  3. **Tarjeta** con cuatro pestañas, descritas abajo.

  Con Docker apagado queda una pastilla pequeña. Tócala para ver el botón **Encender Docker**.
- **La tarjeta** tiene cuatro pestañas:
  - **Resumen**: disco, RAM y CPU; borrar la caché de compilación o las imágenes sin uso; cerrar Docker y compactar, o solo
    cerrarlo sin compactar.
  - **Contenedores**: agrupados por proyecto de Compose. Inicia, detén o reinicia un contenedor, o inicia y detén el grupo
    entero. Los puertos publicados se abren en el navegador con un clic, y cada contenedor tiene sus **registros** en una
    ventana flotante (últimas 200 líneas, se actualizan solas, con botón para copiarlas).
  - **Espacio**: imágenes, volúmenes y redes, una lista a la vez. Las imágenes y los volúmenes muestran su tamaño, y cada
    imagen, el **logo de su lenguaje** (Python, Node, Go, Rust, Java, .NET, PHP, Ruby, PostgreSQL, MySQL, Redis, MongoDB,
    Nginx, o la ballena de Docker si no se reconoce). Se deduce de las variables de la imagen (`PYTHON_VERSION`,
    `PG_MAJOR`…), así que funciona también con imágenes propias; si no hay, del nombre. Solo se borra lo que no usa ningún
    contenedor, con un segundo clic de confirmación. Los volúmenes con **candado** nunca se borran desde aquí. El candado
    protege un volumen por su nombre exacto; para un prefijo, añade una entrada como `miproyecto_*` a `protegidos` en
    `config.json`.
  - **Ajustes**: el tope, el margen de respaldo, reiniciar para compactar, compactar al cerrar Docker, **Notch ›** (modo
    pastilla, tiempo de vuelta y mostrarlo al encender el PC) y ocultar.
- **Compacta solo al cerrar Docker** si hay más de 3 GB por recuperar. Mientras Docker está abierto hace `fstrim` dentro de
  Docker, para que la compactación recupere espacio de verdad.
- **Listas con scroll**: Contenedores muestra el alto de 5 grupos y Espacio, 7 filas. El resto se recorre con la rueda; el
  notch no crece aunque haya 15 proyectos.
- **Avisa si un contenedor se cae**: si termina con error o sin memoria (no cuando lo detienes tú), la pastilla se pone en
  ámbar con su nombre. Escucha los eventos de Docker por su tubería, sin preguntar cada pocos segundos.
- **Historial de compactaciones** en el resumen: un pequeño gráfico del antes y el después.
- **Ctrl + Alt + D** abre y cierra el notch desde cualquier ventana.
- **Avisa si pasas el tope**: la pastilla se marca con un contorno rojo y un mensaje corto.
- **Margen de respaldo** (5 GB por defecto): si el disco pasa de tope + margen, aparece una ventana en el centro de la
  pantalla con 60 s de cuenta atrás. Si no la cancelas, limpia la caché de compilación, cierra Docker, compacta y lo vuelve
  a abrir con los contenedores que estaban corriendo. Se puede desactivar en Ajustes.
- **Ocultar** lo esconde hasta que Docker se vuelva a abrir. Un doble clic en el `.exe` lo muestra al instante.
- **No estorba al encender el PC**: arranca de fondo y el notch aparece al abrir Docker, con doble clic al programa o con
  Ctrl + Alt + D. Se cambia en *Ajustes › Notch › Mostrar al encender el PC*.
- **Cuida tus datos**: nunca borra contenedores. Lo único que borra por su cuenta es la caché de compilación, y solo en el
  reinicio descrito arriba. Las imágenes, los volúmenes y las redes se borran solo cuando tú lo pides, y solo si no los usa
  ningún contenedor.
- **Liviano**: ventana nativa de Windows con transparencia por píxel, sin motor gráfico (~12 MB de RAM; el vigilante de
  fondo, ~8 MB). La lista de contenedores solo se consulta mientras se ve.

## Capturas

| Nivel 1 · en reposo con Docker encendido | Nivel 2 · indicadores |
|---|---|
| ![Pastilla con «Docker encendido»](docs/capturas/nivel-1-pastilla.png) | ![Disco, RAM y CPU](docs/capturas/nivel-2-indicadores.png) |
| **Pasó el tope: contorno rojo** | **Pasó tope + margen: aviso para compactar** |
| ![Pastilla con contorno rojo](docs/capturas/aviso-tope.png) | ![Ventana con cuenta atrás](docs/capturas/aviso-compactar.png) |

Las capturas usan datos de demostración (`VIGIA_DEMO`) sobre un fondo genérico. La de la tarjeta, al comienzo de esta página,
es anterior a la pestaña Espacio.

## Instalación

### Requisitos

- Windows 10 u 11 de 64 bits.
- Docker Desktop sobre WSL 2, versión 4.37 o posterior (la primera con los comandos `docker desktop start` y `stop`), con su
  disco en el sitio por defecto: `%LOCALAPPDATA%\Docker\wsl\disk\docker_data.vhdx`.
- Una cuenta de Windows con permisos de administrador, para instalarlo.

### Descargar

1. Descarga `Vigia-Docker-<versión>-x64.exe` de la
   [última versión](https://github.com/K31NER/vigia-docker/releases/latest). No hay instalador aparte: el programa se
   instala a sí mismo.
2. Abre PowerShell y ejecuta esto, con la versión que descargaste. Windows pedirá permiso de administrador:

   ```powershell
   Start-Process "$env:USERPROFILE\Downloads\Vigia-Docker-0.1.1-x64.exe" -ArgumentList "--instalar" -Verb RunAs -Wait
   ```

3. Abre la copia instalada:

   ```powershell
   & "C:\Program Files\VigiaDocker\Vigia Docker.exe"
   ```

El archivo no está firmado, así que SmartScreen puede avisar. Si confías en la descarga, elige **Más información → Ejecutar
de todas formas**. Para comprobarla antes, compara el resultado de `Get-FileHash` con el `SHA256SUMS.txt` de la misma
versión.

`--instalar` copia el programa a `C:\Program Files\VigiaDocker`, crea la tarea programada que compacta (así no pide permiso
cada vez) y hace que el vigilante arranque con Windows desde ahí. No muestra ningún mensaje al terminar. Tiene que correr como
administrador: desde una terminal normal y sin `-Verb RunAs`, no hace nada.

**Sin instalar**, un doble clic en el archivo descargado abre el notch y permite manejar Docker, pero no puede compactar el
disco ni arrancar con Windows. Se puede instalar después desde el notch, con Docker abierto: **Ajustes → Dar permiso**. La
copia que ya estaba abierta sigue corriendo hasta que cierres la sesión de Windows.

### Actualizar y desinstalar

Para actualizar, vuelve a ejecutar `--instalar` con la versión nueva; luego cierra la sesión de Windows y vuelve a entrar.

Para desinstalar, esto quita la tarea programada y el arranque con Windows:

```powershell
Start-Process "C:\Program Files\VigiaDocker\Vigia Docker.exe" -ArgumentList "--desinstalar" -Verb RunAs -Wait
```

Después cierra la sesión, vuelve a entrar y borra `C:\Program Files\VigiaDocker`. Los ajustes quedan en
`%APPDATA%\VigiaDocker`. El registro de las compactaciones es `C:\Program Files\VigiaDocker\compactar.log`.

### Compilar desde el código

Necesitas [Rust](https://rustup.rs) 1.88 o posterior con las herramientas de compilación de MSVC:

```powershell
cargo build --release
Start-Process ".\target\release\vigia-docker.exe" -ArgumentList "--instalar" -Verb RunAs -Wait
& "C:\Program Files\VigiaDocker\Vigia Docker.exe"
```

Las pruebas se pasan con `cargo test`.

## Cómo compacta

1. Espera 15 segundos después de cerrarse Docker, para que suelte el disco.
2. Si hay otra distribución de WSL abierta, espera y lo avisa. Si no, ejecuta `wsl --shutdown`.
3. La tarea programada corre `diskpart` como administrador: conecta el disco en modo de solo lectura, ejecuta `compact vdisk`
   y lo desconecta.

Esto encoge el archivo del disco. No borra nada de lo que hay dentro.

## Seguridad

La compactación corre como administrador sin preguntar (tarea programada), así que esa parte está cerrada:

- El programa que corre la tarea está en Program Files, donde solo escribe un administrador; si se lanza desde otra carpeta,
  se niega a compactar.
- `diskpart`, `schtasks` y `reg` se llaman por su ruta en System32, no se buscan en la carpeta ni en el PATH.
- La ruta del disco se pide a Windows (no a variables de entorno), se valida, y el guion va directo a diskpart sin archivos
  temporales.
- La compactación elevada no escribe en las carpetas del usuario: avisa que terminó con un evento de Windows y el vigilante,
  sin permisos, guarda el resultado.

Dos cosas más que conviene saber:

- Al instalar, también como administrador, la definición de la tarea se escribe en un archivo de
  `C:\Program Files\VigiaDocker`, donde solo la puede cambiar un administrador, y se borra enseguida. Si no se puede escribir
  ahí, la tarea no se crea.
- Para hacer `fstrim` y medir el disco, arranca un contenedor temporal **con privilegios** de la imagen `alpine`, que Docker
  descarga si no la tienes. Lo hace al abrir Docker, cada 10 minutos más o menos, después de una limpieza y antes de un
  reinicio automático.

## Código

| Archivo | Contenido |
|---|---|
| `src/main.rs` | Modos de arranque: notch, vigilante, instalar y compactar |
| `src/vigilante.rs` | Proceso de fondo: abre el notch y decide cuándo compactar |
| `src/tareas.rs` | Instalación, tarea programada y compactación con `diskpart` |
| `src/sistema.rs` | Todo lo que toca Windows, WSL y Docker |
| `src/datos.rs`, `src/eventos.rs` | Datos y órdenes para Docker, y detección de caídas |
| `src/panel.rs`, `src/vistas/` | La ventana del notch y cada una de sus vistas |
| `src/config.rs` | Ajustes y estado compartido |

## Créditos

- Ballena del ícono: [Kubai Icons](https://github.com/kubai087/kubai-icons) (MIT).
- Logos de los lenguajes: [Simple Icons](https://simpleicons.org) (CC0 1.0). Las marcas pertenecen a sus dueños.
- Íconos de los indicadores: [Material Icons](https://github.com/google/material-design-icons) de Google (Apache 2.0).

Es un proyecto independiente, sin relación con Docker, Inc.

## Licencia

[MIT](LICENSE)
