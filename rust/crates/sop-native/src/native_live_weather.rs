//! One cancellable asynchronous live report. No request runs on the render thread.
use crate::Event;
use sop_app::live_weather as source;
use sop_core::{network::GraphBudget, weather::Kind};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use winit::event_loop::EventLoopProxy;

const REPORT_RESERVATION: usize = 64 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    epoch: u32,
    serial: u64,
}
pub struct Completed {
    key: Key,
    kind: Option<Kind>,
    own: bool,
}
#[derive(Default)]
pub struct State {
    serial: u64,
    pending: Option<Key>,
    job: Option<tokio::task::JoinHandle<()>>,
    next_wall: f64,
    pub last_own: Option<bool>,
    pub failed: bool,
}
pub fn wall_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0., |t| t.as_secs_f64() * 1000.)
}
impl State {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.next_wall = 0.;
        if let Some(job) = &self.job {
            job.abort();
        }
        // Retain the handle until cancellation has actually completed. A new
        // selection cannot create a chain of detached HTTP/DNS workers.
        self.reap();
    }
    pub fn after_start_report(&mut self) {
        self.next_wall=wall_ms()+source::REFRESH_SECONDS*1000.;
    }
    pub fn attempted(&self)->bool { self.next_wall>0. }
    fn reap(&mut self) {
        if self.job.as_ref().is_some_and(|job| job.is_finished()) {
            self.job = None;
        }
    }
    pub fn request(
        &mut self,
        epoch: u32,
        enabled: bool,
        visible: bool,
        budget: &GraphBudget,
        runtime: &tokio::runtime::Runtime,
        proxy: EventLoopProxy<Event>,
    ) {
        if !enabled || self.pending.is_some_and(|key| key.epoch != epoch) {
            self.cancel();
        }
        self.reap();
        if !enabled || !visible || self.job.is_some() || self.pending.is_some() {
            return;
        }
        let now = wall_ms();
        if now < self.next_wall {
            return;
        }
        self.next_wall = now + source::REFRESH_SECONDS * 1000.;
        let Ok(charge) = budget.reserve_memory(REPORT_RESERVATION) else {
            self.failed = true;
            return;
        };
        let Some(serial) = self.serial.checked_add(1) else {
            self.failed = true;
            return;
        };
        self.serial = serial;
        let key = Key { epoch, serial };
        self.pending = Some(key);
        self.failed = false;
        self.job = Some(runtime.spawn(async move {
            let _charge = charge;
            let (kind, own) = report().await;
            let _ = proxy.send_event(Event::LiveWeather(Completed { key, kind, own }));
        }));
    }
    pub fn complete(&mut self, result: Completed, epoch: u32) -> Option<Kind> {
        if self.pending != Some(result.key) || result.key.epoch != epoch {
            return None;
        }
        self.pending = None;
        self.reap();
        self.failed = result.kind.is_none();
        self.last_own = result.kind.map(|_| result.own);
        result.kind
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"pending":self.pending.is_some(),"failed":self.failed,
            "provider":self.last_own.map(|own|if own{"ČHMÚ"}else{"Open-Meteo"}),
            "report_limit_bytes":source::MAX_REPORT_BYTES,"request_reservation_bytes":REPORT_RESERVATION,
            "transport_allocation_hard_cap":false,"timeout_seconds":source::TIMEOUT_SECONDS})
    }
}
impl Drop for State {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn own_url() -> Option<reqwest::Url> {
    let value = std::env::var("SOP_WEATHER_API").ok()?;
    if value.len() > 2048 {
        return None;
    }
    let url = reqwest::Url::parse(&value).ok()?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return None;
    }
    let loopback = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_start_matches('[')
                .trim_end_matches(']')
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    (url.scheme() == "https" || (url.scheme() == "http" && loopback)).then_some(url)
}
async fn get(client: &reqwest::Client, url: reqwest::Url, own: bool) -> Option<Kind> {
    let mut response = client.get(url).send().await.ok()?.error_for_status().ok()?;
    if response
        .content_length()
        .is_some_and(|n| n > source::MAX_REPORT_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(source::MAX_REPORT_BYTES);
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > source::MAX_REPORT_BYTES - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    if own {
        source::own_report(&bytes)
    } else {
        source::open_meteo_report(&bytes)
    }
}
async fn report() -> (Option<Kind>, bool) {
    let builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(source::TIMEOUT_SECONDS))
        .connect_timeout(Duration::from_secs(source::TIMEOUT_SECONDS))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never());
    #[cfg(windows)]
    let builder = builder.dns_resolver(std::sync::Arc::new(crate::audio::weather_dns()));
    let Ok(client) = builder.build() else {
        return (None, false);
    };
    if let Some(url) = own_url()
        && let Ok(Some(kind)) = tokio::time::timeout(
            Duration::from_secs(source::TIMEOUT_SECONDS),
            get(&client, url, true),
        )
        .await
    {
        return (Some(kind), true);
    }
    let url = reqwest::Url::parse(source::OPEN_METEO_URL).expect("fixed Source Open-Meteo URL");
    let kind = tokio::time::timeout(
        Duration::from_secs(source::TIMEOUT_SECONDS),
        get(&client, url, false),
    )
    .await
    .ok()
    .flatten();
    (kind, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_scene_or_cancelled_selection_cannot_publish_report() {
        let expected = Key {
            epoch: 7,
            serial: 3,
        };
        let mut state = State::default();
        assert!(state.pending.replace(expected).is_none());
        assert_eq!(
            state.complete(
                Completed {
                    key: Key {
                        epoch: 6,
                        serial: 3
                    },
                    kind: Some(Kind::Snow),
                    own: true
                },
                7
            ),
            None
        );
        assert_eq!(state.pending, Some(expected));
        state.cancel();
        assert_eq!(
            state.complete(
                Completed {
                    key: expected,
                    kind: Some(Kind::Snow),
                    own: true
                },
                7
            ),
            None
        );
        state.pending = Some(expected);
        assert_eq!(
            state.complete(
                Completed {
                    key: expected,
                    kind: Some(Kind::Rain),
                    own: true
                },
                7
            ),
            Some(Kind::Rain)
        );
        assert_eq!(state.pending, None);
    }

    #[test]
    fn real_http_reader_accepts_source_report_and_refuses_oversized_or_redirected_body() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            for response in [
                "HTTP/1.1 200 OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"kind\":\"rain\"}".to_owned(),
                format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",source::MAX_REPORT_BYTES+1),
                "HTTP/1.1 302 Found\r\nLocation: https://example.invalid/weather\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
            ] {
                let (mut socket,_)=server.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                let mut request=[0;2048];let _=socket.read(&mut request).unwrap();
                socket.write_all(response.as_bytes()).unwrap();
            }
        });
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let client = reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(2))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap();
            let url = reqwest::Url::parse(&format!("http://{address}/weather")).unwrap();
            assert_eq!(get(&client, url.clone(), true).await, Some(Kind::Rain));
            assert_eq!(get(&client, url.clone(), true).await, None);
            assert_eq!(get(&client, url, true).await, None);
        });
        worker.join().unwrap();
    }
}
