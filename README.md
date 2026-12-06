<p align="center">
  <img src="assets/icono-vigia.png" width="128" alt="Ícono de Vigía Docker" />
</p>

<h1 align="center">Vigía Docker</h1>

<p align="center">
  Un notch flotante para Windows que vigila el disco de Docker Desktop y lo compacta solo al cerrarlo.
</p>

## Qué hace

El disco virtual de Docker Desktop en WSL (`docker_data.vhdx`) crece pero nunca se encoge: aunque borres
imágenes o caché, el archivo sigue ocupando lo mismo en Windows. Vigía Docker se encarga de eso.

- **Notch arriba en el centro**, como el de una Mac, que aparece solo cuando Docker Desktop está abierto.
  Muestra el disco frente a un tope (15 GB por defecto), la RAM y la CPU de WSL.
- **Al tocarlo se despliega** con los detalles, el tope configurable y botones para borrar la caché de
  compilación o las imágenes sin uso, o cerrar Docker y compactar.
- **Compacta solo al cerrar Docker** si hay espacio que recuperar: antes hace `fstrim` dentro de Docker para
  que la compactación recupere de verdad.
- **Avisa si pasas el tope**: el anillo se pone rojo y la tarjeta se abre sola.
- **No toca tus datos**: nunca borra contenedores ni volúmenes, solo caché e imágenes que ningún contenedor usa.
- **Liviano**: ventana nativa de Windows con transparencia por píxel (~12 MB de RAM con Docker abierto,
  ~8 MB el vigilante de fondo).

## Instalación

```powershell
cargo build --release
copy target\release\vigia-docker.exe "Vigia Docker.exe"
.\"Vigia Docker.exe" --instalar   # pide administrador una vez
.\"Vigia Docker.exe"
```

`--instalar` crea la tarea programada que compacta (así no pide permiso cada vez) y hace que el vigilante
arranque con Windows. `--desinstalar` lo quita. Los ajustes quedan en `%APPDATA%\VigiaDocker`.

Requisitos: Windows 10/11 con Docker Desktop sobre WSL 2.

## Créditos

- Ballena del ícono: [Kubai Icons](https://github.com/kubai087/kubai-icons) (MIT).
- Íconos de los indicadores: [Material Icons](https://github.com/google/material-design-icons) de Google (Apache 2.0).

## Licencia

[MIT](LICENSE)
