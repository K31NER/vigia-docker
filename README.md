<p align="center">
  <img src="assets/icono-vigia.png" width="128" alt="Ícono de Vigía Docker" />
</p>

<h1 align="center">Vigía Docker</h1>

<p align="center">
  Un notch flotante para Windows que vigila el disco de Docker Desktop y lo compacta solo al cerrarlo.
</p>

## Qué hace

Maneja Docker de forma visual sin abrir Docker Desktop, y se ocupa de que su disco no crezca sin control: el
disco virtual de Docker en WSL (`docker_data.vhdx`) crece pero nunca se encoge solo.

- **Notch arriba en el centro**, como el de una Mac, en tres niveles:
  1. **Pastilla**: solo el estado («Docker encendido», o el aviso en rojo si pasas el tope).
  2. **Indicadores**: el disco frente a un tope (15 GB por defecto), la RAM y la CPU de WSL. Vuelve sola a
     la pastilla al quitar el ratón (3 s por defecto, configurable hasta 60 s o desactivable).
  3. **Tarjeta** con cuatro pestañas (abajo).

  Con Docker apagado queda una pastilla con el botón **Encender Docker**.
- **La tarjeta** tiene cuatro pestañas:
  - **Resumen**: disco, RAM y CPU; borrar caché de compilación o imágenes sin uso; cerrar Docker y
    compactar, o solo cerrarlo sin compactar.
  - **Contenedores**: agrupados por proyecto de compose; iniciar, detener o reiniciar un contenedor o el
    grupo entero. Los puertos publicados se abren en el navegador con un clic, y cada contenedor tiene sus
    **registros** en una ventana flotante (últimas 200 líneas, se actualizan solas, con botón para copiarlas).
  - **Espacio**: imágenes, volúmenes y redes, con un selector para ver una lista a la vez (7 filas y el resto con la rueda). Las imágenes y volúmenes con su tamaño, y el **logo del lenguaje** de cada imagen (Python, Node,
    Go, Rust, Java, .NET, PHP, Ruby, PostgreSQL, MySQL, Redis, MongoDB, Nginx; la ballena de Docker si no se
    reconoce). Se deduce de las variables de la imagen (`PYTHON_VERSION`, `PG_MAJOR`…), así que funciona
    también con imágenes propias. Solo se borra lo que no usa ningún contenedor, con
    doble clic de confirmación; los volúmenes con **candado** (nombre exacto o prefijo con `*`, por ejemplo
    `miproyecto_*`) nunca se borran desde aquí.
  - **Ajustes**: el tope, el margen de respaldo, reiniciar para compactar, compactar al cerrar Docker,
    **Notch ›** (modo pastilla y tiempo de vuelta) y ocultar.
- **Compacta solo al cerrar Docker** si hay espacio que recuperar: antes hace `fstrim` dentro de Docker para
  que la compactación recupere de verdad.
- **Listas de 5 con scroll**: contenedores, imágenes y volúmenes muestran 5 filas y el resto se recorre con la
  rueda, con una barrita de posición; el notch no crece aunque haya 15 proyectos.
- **Avisa si un contenedor se cae**: si termina con error o sin memoria (no cuando lo detienes tú), la pastilla
  se pone en ámbar con su nombre. Escucha los eventos de Docker por su tubería, sin preguntar cada pocos segundos.
- **Historial de compactaciones** en el resumen: un mini gráfico del antes y el después.
- **Atajo Ctrl + Alt + D** para abrir y cerrar el notch desde cualquier ventana.
- **Avisa si pasas el tope**: la pastilla se marca con un contorno rojo y un mensaje corto.
- **Margen de respaldo** (5 GB por defecto): si el disco pasa de tope + margen, aparece una ventana en el
  centro de la pantalla con 60 s de cuenta atrás. Si no se cancela, limpia la caché, cierra Docker, compacta
  y lo vuelve a abrir levantando los contenedores que estaban corriendo.
- **Ocultar** lo esconde hasta que Docker se vuelva a abrir; hacer doble clic en el `.exe` lo muestra al instante.
- **No estorba al encender el PC**: arranca de fondo sin mostrarse y el notch aparece al abrir Docker, con doble
  clic al programa o con Ctrl + Alt + D. En Ajustes › Notch › «Mostrar al encender el PC» se puede cambiar.
- **No toca tus datos**: nunca borra contenedores ni volúmenes, solo caché e imágenes que ningún contenedor usa.
- **Liviano**: ventana nativa de Windows con transparencia por píxel, sin motor gráfico (~12 MB de RAM;
  el vigilante de fondo, ~8 MB). La lista de contenedores solo se consulta mientras se ve.

## Capturas

| Nivel 1 · en reposo con Docker encendido | Nivel 2 · indicadores |
| --- | --- |
| ![Pastilla con «Docker encendido»](docs/capturas/nivel-1-pastilla.png) | ![Disco, RAM y CPU](docs/capturas/nivel-2-indicadores.png) |

**Nivel 3 · tarjeta con pestañas**

![Tarjeta desplegada con el resumen](docs/capturas/nivel-3-tarjeta.png)

| Pasó el tope: contorno rojo | Pasó tope + margen: aviso para compactar |
| --- | --- |
| ![Pastilla con contorno rojo](docs/capturas/aviso-tope.png) | ![Ventana con cuenta atrás](docs/capturas/aviso-compactar.png) |

Las capturas usan datos de demostración (`VIGIA_DEMO`) sobre un fondo genérico.

## Instalación

```powershell
cargo build --release
.	arget
eleaseigia-docker.exe --instalar   # pide administrador una vez
& "C:\Program Files\VigiaDocker\Vigia Docker.exe"
```

`--instalar` copia el programa a `C:\Program Files\VigiaDocker`, crea la tarea programada que compacta (así
no pide permiso cada vez) y hace que el vigilante arranque con Windows desde ahí. Para actualizar, se vuelve a
correr `--instalar` con la versión nueva. `--desinstalar` quita la tarea y el arranque. Los ajustes quedan en
`%APPDATA%\VigiaDocker`; el registro de las compactaciones, en `Program Files\VigiaDocker\compactar.log`.

Requisitos: Windows 10/11 con Docker Desktop sobre WSL 2.

## Seguridad

La compactación corre como administrador sin preguntar (tarea programada), así que esa parte está cerrada:

- El programa que corre la tarea está en Program Files, donde solo escribe un administrador; si se lanza
  desde otra carpeta, se niega a compactar.
- `diskpart`, `schtasks` y `reg` se llaman por su ruta en System32, no se buscan en la carpeta ni en el PATH.
- La ruta del disco se pide a Windows (no a variables de entorno), se valida, y el guion va directo a diskpart
  sin archivos temporales.
- La parte elevada no escribe en las carpetas del usuario: avisa que terminó con un evento de Windows y el
  vigilante, sin permisos, guarda el resultado.

## Créditos

- Ballena del ícono: [Kubai Icons](https://github.com/kubai087/kubai-icons) (MIT).
- Logos de los lenguajes: [Simple Icons](https://simpleicons.org) (CC0 1.0). Las marcas pertenecen a sus dueños.
- Íconos de los indicadores: [Material Icons](https://github.com/google/material-design-icons) de Google (Apache 2.0).

## Licencia

[MIT](LICENSE)
