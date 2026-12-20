#![windows_subsystem = "windows"]
// Temp Cleaner (Rust) — очистка временных файлов и кэшей Windows.
// При запуске без прав администратора перезапускает себя через UAC.
// Веб-интерфейс: http://localhost:5035
// Закрыли вкладку — процесс сам завершается через ~15 секунд (heartbeat).
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

const PORT: u16 = 5035;
static LAST_BEAT: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn touch() { LAST_BEAT.store(now_secs(), Ordering::SeqCst); }

fn is_admin() -> bool {
    // high integrity level SID в токене
    let mut cmd = Command::new("whoami");
    cmd.args(["/groups", "/fo", "csv", "/nh"]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).contains("S-1-16-12288"),
        Err(_) => false,
    }
}

fn ensure_admin() {
    if is_admin() {
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return,
    };
    // перезапуск с запросом UAC; эта копия завершается
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command",
              &format!("Start-Process -FilePath '{}' -Verb RunAs", exe.to_string_lossy())]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    if cmd.output().map(|o| o.status.success()).unwrap_or(false) {
        std::process::exit(0);
    }
    // не вышло (отменили UAC) — работаем без админки
}

struct Category {
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    path: String,
}

fn categories() -> Vec<Category> {
    let temp = std::env::var("TEMP").unwrap_or_else(|_| r"C:\Users\Public".into());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| temp.clone());
    vec![
        Category { id: "temp_user", name: "Временные файлы пользователя",
                   desc: "%TEMP% — мусор установщиков и программ", path: temp },
        Category { id: "temp_win", name: "Временные файлы Windows",
                   desc: r"C:\Windows\Temp — системный мусор", path: r"C:\Windows\Temp".into() },
        Category { id: "prefetch", name: "Prefetch",
                   desc: "Кэш предзагрузки программ", path: r"C:\Windows\Prefetch".into() },
        Category { id: "crashdumps", name: "Дампы крашей",
                   desc: "Минидампы упавших программ",
                   path: format!(r"{}\CrashDumps", local) },
        Category { id: "logs_win", name: "Старые логи Windows",
                   desc: "Логи установок и обновлений", path: r"C:\Windows\Logs".into() },
    ]
}

fn dir_size(path: &Path, max_files: usize) -> (u64, usize) {
    let mut total = 0u64;
    let mut files = 0usize;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) { Ok(r) => r, Err(_) => continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(m) = p.metadata() {
                total += m.len();
                files += 1;
                if files >= max_files {
                    return (total, files);
                }
            }
        }
    }
    (total, files)
}

fn reason(e: &std::io::Error) -> String {
    // коды ошибок Windows: 5 = отказано, 32/33 = файл занят другим процессом
    match e.raw_os_error() {
        Some(5) => "отказано в доступе (файл защищён)".into(),
        Some(32) | Some(33) => "занят запущенной программой".into(),
        Some(2) | Some(3) => "уже удалён".into(),
        _ => match e.kind() {
            std::io::ErrorKind::PermissionDenied => "отказано в доступе".into(),
            std::io::ErrorKind::NotFound => "уже удалён".into(),
            _ => {
                let t = e.to_string();
                t.chars().take(80).collect()
            }
        },
    }
}

// Удаляет содержимое папки пофайлово (видно, что именно занято).
// Возвращает (освобождено_байт, пропущенные [(имя, причина)]).
fn remove_dir_contents(path: &Path) -> (u64, Vec<(String, String)>) {
    let mut freed = 0u64;
    let mut skipped: Vec<(String, String)> = Vec::new();
    // собираем все файлы и папки
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = match std::fs::read_dir(&dir) {
            Ok(r) => r,
            Err(e) => {
                skipped.push((dir.file_name().map(|n| n.to_string_lossy().to_string())
                                  .unwrap_or_else(|| dir.to_string_lossy().to_string()), reason(&e)));
                continue;
            }
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p.clone());
                dirs.push(p);
            } else {
                files.push(p);
            }
        }
    }
    // файлы
    for f in files {
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        match std::fs::remove_file(&f) {
            Ok(_) => freed += size,
            Err(e) => skipped.push((f.file_name().map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_default(), reason(&e))),
        }
    }
    // папки снизу вверх (глубокие первыми)
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(&d); // непустые (с залоченными файлами) просто останутся
    }
    (freed, skipped)
}

fn fmt_size(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["Б", "КБ", "МБ", "ГБ"] {
        if v < 1024.0 || unit == "ГБ" {
            return if unit == "Б" { format!("{} Б", n) } else { format!("{:.1} {}", v, unit) };
        }
        v /= 1024.0;
    }
    unreachable!()
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn read_request(stream: &mut TcpStream) -> (String, String, Vec<u8>) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let mut headers_end = None;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if headers_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") { headers_end = Some(pos); }
                }
                if let Some(pos) = headers_end {
                    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                    let clen: usize = head.lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse().ok()))
                        .unwrap_or(0);
                    if buf.len() >= pos + 4 + clen {
                        let line = head.lines().next().unwrap_or("").to_string();
                        let mut p = line.split_whitespace();
                        return (p.next().unwrap_or("").into(), p.next().unwrap_or("/").into(),
                                buf[pos + 4..pos + 4 + clen].to_vec());
                    }
                }
            }
            Err(_) => break,
        }
    }
    (String::new(), String::new(), Vec::new())
}

fn send(stream: &mut TcpStream, ctype: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
                       ctype, body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

// массив строк "ids":["a","b"]
fn json_ids(body: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(body);
    let mut out = Vec::new();
    let mut in_str = false;
    let mut cur = String::new();
    for c in s.chars() {
        match c {
            '"' => {
                if in_str && !cur.is_empty() { out.push(cur.clone()); }
                cur.clear();
                in_str = !in_str;
            }
            ']' if !in_str => break,
            c if in_str => cur.push(c),
            _ => {}
        }
    }
    // первый элемент — само слово ids; убираем его
    if !out.is_empty() { out.remove(0); }
    out
}

const HTML: &str = include_str!("index.html");

fn main() {
    ensure_admin();
    touch();
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn GetConsoleWindow() -> *mut core::ffi::c_void;
            fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
        }
        let w = GetConsoleWindow();
        if !w.is_null() { ShowWindow(w, 0); }
    }
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(400));
        let _ = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &format!("http://localhost:{}", PORT)])
            .spawn();
    });
    thread::spawn(|| loop {
        thread::sleep(Duration::from_secs(3));
        if now_secs().saturating_sub(LAST_BEAT.load(Ordering::SeqCst)) > 15 {
            std::process::exit(0);
        }
    });

    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("bind");
    for stream in listener.incoming() {
        let mut stream = match stream { Ok(s) => s, Err(_) => continue };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
        thread::spawn(move || {
            let (method, path, body) = read_request(&mut stream);
            let path = path.split('?').next().unwrap_or("/").to_string();
            match (method.as_str(), path.as_str()) {
                ("GET", "/") => { touch(); send(&mut stream, "text/html; charset=utf-8", HTML.as_bytes()); }
                ("GET", "/api/heartbeat") => { touch(); send(&mut stream, "application/json", b"{\"ok\":true}"); }
                ("POST", "/api/analyze") => {
                    let cats: Vec<String> = categories().iter().map(|c| {
                        let exists = Path::new(&c.path).is_dir();
                        let size = if exists { dir_size(Path::new(&c.path), 20000).0 } else { 0 };
                        format!("{{\"id\":\"{}\",\"name\":\"{}\",\"desc\":\"{}\",\"path\":\"{}\",\"exists\":{},\"size\":{}}}",
                                c.id, esc(c.name), esc(c.desc), esc(&c.path), exists, size)
                    }).collect();
                    send(&mut stream, "application/json; charset=utf-8",
                         format!("{{\"categories\":[{}]}}", cats.join(",")).as_bytes());
                }
                ("POST", "/api/clean") => {
                    let ids = json_ids(&body);
                    let mut log: Vec<String> = Vec::new();
                    let mut freed_total = 0u64;
                    let mut errors_total = 0usize;
                    for c in categories() {
                        if !ids.iter().any(|i| i == c.id) || !Path::new(&c.path).is_dir() {
                            continue;
                        }
                        log.push(format!("Чищу: {}...", c.name));
                        let (freed, skipped) = remove_dir_contents(Path::new(&c.path));
                        freed_total += freed;
                        errors_total += skipped.len();
                        log.push(format!("  ✔ {}: освобождено {}{}", c.name, fmt_size(freed),
                                         if !skipped.is_empty() { format!(", пропущено объектов: {}", skipped.len()) } else { String::new() }));
                        for (name, why) in skipped.iter().take(10) {
                            log.push(format!("    ⤷ {}{}", name,
                                             if why.is_empty() { String::new() } else { format!(" ({})", why) }));
                        }
                        if skipped.len() > 10 {
                            log.push(format!("    ⤷ ...и ещё {}", skipped.len() - 10));
                        }
                    }
                    log.push(format!("Готово. Всего освобождено: {}", fmt_size(freed_total)));
                    let logs: Vec<String> = log.iter().map(|l| format!("\"{}\"", esc(l))).collect();
                    send(&mut stream, "application/json; charset=utf-8",
                         format!("{{\"freed\":{},\"errors\":{},\"log\":[{}]}}",
                                 freed_total, errors_total, logs.join(",")).as_bytes());
                }
                _ => { let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"); }
            }
        });
    }
}
