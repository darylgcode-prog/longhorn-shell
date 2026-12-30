# Créditos

Estas partes de Longhorn Shell están adaptadas de Norbanner (https://github.com/NobodyNot543/Norbanner):

- `src/bandeja.rs`: recepción de los iconos de la bandeja, de `apps/shell/src/tray_host.rs`
- `src/escritorio.rs`: lectura del orden de los iconos y ventana al fondo, de `crates/norbanner-shell/src/desktop_items.rs` y `apps/shell/src/desktop.rs`
- `src/sistema.rs` y `src/main.rs`: manejo de la tecla Windows con programas de administrador, de `apps/shell/src/hotkeys.rs`

Su licencia:

```
MIT License

Copyright (c) 2026 Norbanner contributors
Copyright (c) 2026 Muelle contributors (original work this project is based on)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## rustyfiles

Los comprimidos (.zip, 7z, RAR, tar, ISO…) se leen y se extraen con `rf-archive`, la pieza de comprimidos de rustyfiles (https://github.com/gelenmedya/rustyfiles), que a su vez usa `rarchive`, del mismo autor. Longhorn la usa tal como viene, fijada a la versión 1.3.5 de rustyfiles (ver `Cargo.toml`):

- `src/comprimidos.rs`: el puente entre esa pieza y el Explorador (código propio de Longhorn)
- `src/comprimidos/avisos.rs`: los avisos de la pieza en español, tomados de las traducciones de rustyfiles (`crates/rf-app/locales/es-419.json`)

Su licencia:

```
MIT License

Copyright (c) 2026 Özer Güzel (gelenmedya)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Otras piezas

Las demás piezas de Rust con que se compila el programa están listadas en `Cargo.lock`, cada una con su propia licencia (MIT, Apache-2.0 o BSD).
