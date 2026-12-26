//! Descargas por HTTPS con lo que trae Windows.
use crate::sistema::*;
use windows::core::*;
use windows::Win32::Networking::WinHttp::*;

/// Devuelve el código de respuesta y el contenido. `avance` recibe lo bajado y el total; si devuelve false, se cancela.
pub fn bajar(host: &str, ruta: &str, tope: usize, avance: &dyn Fn(usize, usize) -> bool) -> std::result::Result<(u32, Vec<u8>), String> {
    let (host, puerto, seguro) = if cfg!(feature = "volcar") { ("127.0.0.1", 8099, WINHTTP_OPEN_REQUEST_FLAGS(0)) } else { (host, 443, WINHTTP_FLAG_SECURE) };
    let (h, r) = (ws(host), ws(ruta));
    let mut b = vec![];
    let mut o = Err("Sin conexión".to_string());
    unsafe {
        let s = WinHttpOpen(w!("LonghornShell"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0);
        if s.is_null() { return o; }
        let _ = WinHttpSetTimeouts(s, 8000, 8000, 10000, 15000);
        let c = WinHttpConnect(s, PCWSTR(h.as_ptr()), puerto, 0);
        let q = if c.is_null() { std::ptr::null_mut() } else { WinHttpOpenRequest(c, w!("GET"), PCWSTR(r.as_ptr()), None, None, std::ptr::null(), seguro) };
        if !q.is_null() && WinHttpSendRequest(q, None, None, 0, 0, 0).is_ok() && WinHttpReceiveResponse(q, std::ptr::null_mut()).is_ok() {
            let num = |k: u32| { let (mut v, mut n) = (0u32, 4u32); WinHttpQueryHeaders(q, k | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut v as *mut _ as *mut _), &mut n, std::ptr::null_mut()).ok().map(|_| v) };
            let (codigo, total) = (num(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0), num(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as usize);
            let mut t = vec![0u8; 65536];
            let mut n = 0;
            o = loop {
                if WinHttpReadData(q, t.as_mut_ptr() as *mut _, t.len() as u32, &mut n).is_err() { break Err("Se cortó la conexión".into()); }
                // una descarga incompleta no sirve: daría una imagen a medias
                if n == 0 { break if total > 0 && b.len() < total { Err("Se cortó la conexión".into()) } else { Ok((codigo, std::mem::take(&mut b))) }; }
                b.extend_from_slice(&t[..n as usize]);
                if b.len() > tope { break Err("El archivo es demasiado grande".into()); }
                if !avance(b.len(), total) { break Err("Cancelado".into()); }
            };
        }
        for x in [q, c, s] { if !x.is_null() { let _ = WinHttpCloseHandle(x); } }
    }
    o
}
/// Pedido con cuerpo, para conversar con una IA. `propio` es un servicio en este mismo computador.
pub fn enviar(host: &str, puerto: u16, propio: bool, ruta: &str, cabeceras: &str, cuerpo: Option<&str>) -> std::result::Result<(u32, String), String> {
    let (host, puerto, seguro) = if cfg!(feature = "volcar") { ("127.0.0.1", 8099, false) } else { (host, puerto, !propio) };
    let (h, r, k) = (ws(host), ws(ruta), cabeceras.encode_utf16().collect::<Vec<u16>>());
    let mut o = Err(if propio { "No encontré ese programa funcionando en tu computador".to_string() } else { "Sin conexión".to_string() });
    unsafe {
        let s = WinHttpOpen(w!("LonghornShell"), if propio { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY }, None, None, 0);
        if s.is_null() { return o; }
        // un modelo en el propio equipo puede tardar bastante en su primera respuesta
        let _ = WinHttpSetTimeouts(s, 6000, 6000, 15000, if propio { 180_000 } else { 60_000 });
        let c = WinHttpConnect(s, PCWSTR(h.as_ptr()), puerto, 0);
        let q = if c.is_null() { std::ptr::null_mut() } else { WinHttpOpenRequest(c, if cuerpo.is_some() { w!("POST") } else { w!("GET") }, PCWSTR(r.as_ptr()), None, None, std::ptr::null(), if seguro { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }) };
        let b = cuerpo.unwrap_or("").as_bytes();
        if !q.is_null() && WinHttpSendRequest(q, if k.is_empty() { None } else { Some(&k) }, if b.is_empty() { None } else { Some(b.as_ptr() as *const _) }, b.len() as u32, b.len() as u32, 0).is_ok() && WinHttpReceiveResponse(q, std::ptr::null_mut()).is_ok() {
            let (mut v, mut n) = (0u32, 4u32);
            let _ = WinHttpQueryHeaders(q, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut v as *mut _ as *mut _), &mut n, std::ptr::null_mut());
            let (mut t, mut todo) = (vec![0u8; 32768], vec![]);
            o = loop {
                if WinHttpReadData(q, t.as_mut_ptr() as *mut _, t.len() as u32, &mut n).is_err() { break Err("Se cortó la conexión".into()); }
                if n == 0 { break Ok((v, String::from_utf8_lossy(&todo).into_owned())); }
                todo.extend_from_slice(&t[..n as usize]);
                if todo.len() > 4_000_000 { break Err("Respuesta demasiado larga".into()); }
            };
        }
        for x in [q, c, s] { if !x.is_null() { let _ = WinHttpCloseHandle(x); } }
    }
    o
}
pub fn json(host: &str, ruta: &str) -> std::result::Result<serde_json::Value, String> {
    let (c, b) = bajar(host, ruta, 4_000_000, &|_, _| true)?;
    if c == 429 { return Err("Demasiadas búsquedas seguidas. Espera un minuto.".into()); }
    if c != 200 && c != 400 { return Err(format!("El sitio respondió con el error {c}")); }
    serde_json::from_slice(&b).map_err(|_| "Respuesta que no se entiende".into())
}
pub fn cod(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
