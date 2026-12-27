//! One local request to the existing supervised downloader. All admission stays in the client.
use crate::Runtime;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

fn describe([stage, reason]: [u8; 2]) -> String {
    let label = match (stage, reason) {
        (16, 0) => return "Up to date".into(),
        (17, 0) => return "Already syncing".into(),
        (_, 83) => "Guard timeout",
        (_, 84) => "HTTPS timeout",
        (_, 85) => "SD timeout",
        (_, 86) => "Scan timeout",
        (_, 65..=72 | 87) => "SD window",
        (_, 88) => "Short download",
        (_, 89) => "File mismatch",
        (_, 90) => "HTTP error",
        (_, 91) => "Access denied",
        (_, 92) => "Not found",
        (_, 93) => "TLS error",
        (_, 95) => "Server busy",
        (_, 96) => "Range error",
        (_, 94) => "Network error",
        (_, 26) => "Connect charger",
        (_, 40) => "Check battery",
        (_, 36 | 38) => "USB active",
        (_, 41) => "Check clock",
        (_, 42..=46 | 30) => "Check Wi-Fi",
        (_, 24 | 20) => "Card setup",
        (_, 47..=49 | 55) => "Check card",
        (_, 50 | 57 | 8) => "Low space",
        (5, _) => "SD locked",
        (10, _) => "Server",
        (11, _) => "Download",
        (13, _) => "Scan",
        _ => "Stopped",
    };
    format!("{label} {stage}/{reason}")
}

fn progress(kind: u8, numbers: [u32; 4]) -> String {
    let [current, total, kbps, seconds] = numbers;
    let eta = match seconds {
        0 => String::new(),
        1..=3599 => format!(" ~{}:{:02}", seconds / 60, seconds % 60),
        _ => format!(" ~{}h{:02}", seconds / 3600, (seconds % 3600) / 60),
    };
    match kind {
        2 => "Waiting for Wi-Fi".into(),
        3 => "Reconnecting…".into(),
        4 => "Waiting for clock".into(),
        5 if total > 0 => format!("Checking {current}/{total}"),
        5 => "Checking files…".into(),
        8 => "Waiting for data".into(),
        6 => "Updating library…".into(),
        7 => "Artwork & lists…".into(),
        _ if total == 0 => "Syncing…".into(),
        _ if kbps >= 1000 => format!(
            "{current}/{total} {:.1} MB/s{eta}",
            f64::from(kbps) / 1000.0
        ),
        _ if kbps > 0 => format!("{current}/{total} {kbps} KB/s{eta}"),
        _ => format!("{current}/{total}"),
    }
}

fn read_reply(mut stream: impl Read, mut update: impl FnMut(String)) -> std::io::Result<String> {
    loop {
        let mut result = [0; 2];
        stream.read_exact(&mut result)?;
        if result[0] != 250 {
            return Ok(describe(result));
        }
        let mut numbers = [0; 4];
        for n in &mut numbers {
            let mut bytes = [0; 4];
            stream.read_exact(&mut bytes)?;
            *n = u32::from_be_bytes(bytes);
        }
        update(progress(result[1], numbers));
    }
}
fn ask(send: &std::sync::mpsc::Sender<(String, bool)>) -> std::io::Result<String> {
    let mut socket = UnixStream::connect("/run/audioteka/sync.sock")?;
    socket.set_write_timeout(Some(Duration::from_secs(2)))?;
    socket.set_read_timeout(Some(Duration::from_secs(1800)))?;
    socket.write_all(b"LIVE\n")?;
    read_reply(socket, |text| {
        let _ = send.send((text, false));
    })
}

fn snapshot(bytes: &[u8]) -> Option<String> {
    if bytes.len() != 18 || bytes[0] != 250 {
        return None;
    }
    let mut values = [0; 4];
    for (i, n) in values.iter_mut().enumerate() {
        let start = 2 + i * 4;
        *n = u32::from_be_bytes(bytes[start..start + 4].try_into().ok()?);
    }
    Some(progress(bytes[1], values))
}

fn active_status() -> Option<String> {
    let file = std::fs::File::open("/run/audioteka/live.bin").ok()?;
    let age = file.metadata().ok()?.modified().ok()?.elapsed().ok()?;
    if age > Duration::from_secs(8) {
        return None;
    }
    let mut buf = Vec::new();
    file.take(19).read_to_end(&mut buf).ok()?;
    snapshot(&buf)
}

impl Runtime {
    fn observe_sync(&mut self) {
        if self.model.screen != reborn_core::Screen::Update
            || self
                .sync_poll
                .is_some_and(|t| t.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        self.sync_poll = Some(std::time::Instant::now());
        let status = if let Some(active) = active_status() {
            self.sync_background = true;
            active
        } else if self.sync_background {
            self.sync_background = false;
            std::fs::read("/run/audioteka/last.code")
                .ok()
                .and_then(|b| match b.as_slice() {
                    [stage, reason, ..] if *reason != 1 => Some(describe([*stage, *reason])),
                    _ => None,
                })
                .unwrap_or_default()
        } else {
            return;
        };
        if self.model.sync_status != status {
            self.model.sync_status = status;
            self.dirty.mark_render();
        }
    }

    pub(crate) fn request_sync(&mut self) {
        if self.sync_reply.is_some() {
            self.ui.flash("Already syncing");
            return;
        }
        let (send, recv) = std::sync::mpsc::channel();
        if std::thread::Builder::new()
            .name("sync-now".into())
            .spawn(move || {
                let answer = ask(&send).unwrap_or_else(|_| "Service unavailable".into());
                let _ = send.send((answer, true));
            })
            .is_err()
        {
            self.ui.flash("Service unavailable");
            return;
        }
        self.sync_background = false;
        self.sync_reply = Some(recv);
        self.model.sync_status = "Syncing…".into();
        self.dirty.mark_render();
    }

    pub(crate) fn poll_sync_reply(&mut self) {
        let Some(recv) = self.sync_reply.as_ref() else {
            self.observe_sync();
            return;
        };
        let (mut answer, mut finished) = match recv.try_recv() {
            Ok(s) => s,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => ("Service unavailable".into(), true),
        };
        while let Ok(next) = recv.try_recv() {
            (answer, finished) = next;
        }
        if finished {
            self.sync_reply = None;
            self.ui.flash(&answer);
        } else if self.model.sync_status == answer {
            return;
        }
        self.model.sync_status = answer;
        self.dirty.mark_render();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn live_sync_preserves_final_result() {
        let mut b = vec![250, 1];
        for n in [12u32, 47, 2400, 201] {
            b.extend(n.to_be_bytes());
        }
        b.extend([250, 2]);
        b.extend([0; 16]);
        b.extend([16, 0]);
        assert_eq!(super::snapshot(&b[..18]).unwrap(), "12/47 2.4 MB/s ~3:21");
        assert!(super::snapshot(&b[..12]).is_none());
        assert_eq!(super::progress(3, [12, 47, 2400, 201]), "Reconnecting…");
        assert_eq!(
            super::progress(1, [12, 47, 843, 3602]),
            "12/47 843 KB/s ~1h00"
        );
        let mut rows = Vec::new();
        assert_eq!(
            super::read_reply(&b[..], |s| rows.push(s)).unwrap(),
            "Up to date"
        );
        assert_eq!(rows, ["12/47 2.4 MB/s ~3:21", "Waiting for Wi-Fi"]);
        assert!(super::read_reply(&b[..9], |_| {}).is_err());
        assert_eq!(
            super::read_reply(&[11, 83][..], |_| {}).unwrap(),
            "Guard timeout 11/83"
        );
    }

    #[test]
    fn download_cause_is_visible() {
        for (code, label) in [
            (45, "Check Wi-Fi"),
            (83, "Guard timeout"),
            (84, "HTTPS timeout"),
            (85, "SD timeout"),
            (67, "SD window"),
            (86, "Scan timeout"),
        ] {
            assert_eq!(super::describe([11, code]), format!("{label} 11/{code}"));
        }
    }

    #[test]
    fn manual_results_name_power_usb_and_completed_sync() {
        assert_eq!(super::describe([16, 0]), "Up to date");
        assert_eq!(super::describe([2, 26]), "Connect charger 2/26");
        assert_eq!(super::describe([6, 36]), "USB active 6/36");
    }
}
