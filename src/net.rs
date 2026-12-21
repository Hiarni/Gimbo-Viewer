//! HTTPS with WinHTTP (part of Windows): the GitHub release answer and the update download.
//! Redirects (GitHub sends downloads to its file servers) are followed by WinHTTP itself.

use std::ffi::c_void;
use std::io::Write;
use std::path::Path;

use windows::Win32::Networking::WinHttp::*;
use windows::core::PCWSTR;

use crate::util::{self, tx};

struct H(*mut c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

pub struct Response {
    pub status: u32,
    pub length: u64,
    req: H,
    _conn: H,
    _session: H,
}

fn split_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    Some((host.to_string(), path.to_string()))
}

/// Sends a GET request and reads the status line and headers.
pub fn open(url: &str, accept: &str) -> Result<Response, String> {
    let (host, path) = split_url(url).ok_or_else(|| format!("URL: {url}"))?;
    let agent = util::wide(concat!("GimboViewer/", env!("CARGO_PKG_VERSION")));
    let host_w = util::wide(&host);
    let path_w = util::wide(&path);
    let verb = util::wide("GET");
    let offline = || tx("Keine Verbindung zu GitHub", "No connection to GitHub").to_string();
    unsafe {
        let session = H(WinHttpOpen(PCWSTR(agent.as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if session.0.is_null() {
            return Err(offline());
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let conn = H(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), 443, 0));
        if conn.0.is_null() {
            return Err(offline());
        }
        let req = H(WinHttpOpenRequest(conn.0, PCWSTR(verb.as_ptr()), PCWSTR(path_w.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if req.0.is_null() {
            return Err(offline());
        }
        let headers = util::wide(&format!("Accept: {accept}\r\nX-GitHub-Api-Version: 2022-11-28"));
        let _ = WinHttpAddRequestHeaders(req.0, &headers[..headers.len() - 1], WINHTTP_ADDREQ_FLAG_ADD);
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).map_err(|e| {
            util::trace(&format!("WinHTTP senden {host}: {e}"));
            offline()
        })?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).map_err(|e| {
            util::trace(&format!("WinHTTP Antwort {host}: {e}"));
            offline()
        })?;
        let mut status = 0u32;
        let mut len = 4u32;
        let _ = WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut len,
            std::ptr::null_mut(),
        );
        let mut length = 0u64;
        let mut len8 = 8u32;
        let _ = WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64,
            PCWSTR::null(),
            Some(&mut length as *mut u64 as *mut c_void),
            &mut len8,
            std::ptr::null_mut(),
        );
        Ok(Response { status, length, req, _conn: conn, _session: session })
    }
}

impl Response {
    /// Next piece of the body; 0 at the end.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        let mut n = 0u32;
        unsafe { WinHttpReadData(self.req.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n) }
            .map_err(|_| tx("Verbindung abgebrochen", "Connection lost").to_string())?;
        Ok(n as usize)
    }

    pub fn body(mut self, limit: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = self.read(&mut buf)?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&buf[..n]);
            if out.len() > limit {
                return Err("zu groß".into());
            }
        }
    }
}

/// Downloads to a file; `progress(done, total)` after each piece, `stop()` cancels.
pub fn download(url: &str, dest: &Path, progress: &mut dyn FnMut(u64, u64), stop: &dyn Fn() -> bool) -> Result<(), String> {
    let mut r = open(url, "application/octet-stream")?;
    if r.status != 200 {
        return Err(format!("HTTP {}", r.status));
    }
    let total = r.length;
    let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        if stop() {
            return Err(tx("Abgebrochen", "Cancelled").into());
        }
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    if total > 0 && done != total {
        return Err(tx("Download unvollständig", "Download incomplete").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Needs the internet: cargo test -- --ignored net_live
    #[test]
    #[ignore]
    fn net_live() {
        let r = super::open("https://api.github.com/repos/Hiarni/Gimbo-Launcher/releases/latest", "application/vnd.github+json").unwrap();
        assert_eq!(r.status, 200);
        let b = r.body(4 << 20).unwrap();
        assert!(crate::json::parse(&String::from_utf8_lossy(&b)).is_some());
    }
}
