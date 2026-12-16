//! OpenFreeMap background for the Source poster. One outstanding request per
//! open map. A pan supersedes the image, but keeps the paid tile cache.
use anyhow::{Context, Result, ensure};
use sop_world::{
    geo::{
        LocalProjection,
        poster_sheet::{Builder, Fonts, Key, MAX_TILE, Plan, STACKS, Sheet, View},
    },
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tokio::runtime::{Handle, Runtime};
const ROOT: &str = "https://tiles.openfreemap.org/planet";
const CACHE: usize = 24 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Maps {
    cache: Option<Store>,
    pending: Option<Request>,
    ready: Option<Published>,
    wanted: Option<(View, Instant)>,
    error: Option<String>,
    retry: Option<Instant>,
}
struct Published {
    pixels: Arc<Sheet>,
    credit: TemporaryCpu,
}
struct Request {
    cancelled: Arc<AtomicBool>,
    rx: mpsc::Receiver<(Store, Result<Published>)>,
}
impl Drop for Request {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
struct Store {
    rows: VecDeque<(Key, Vec<u8>)>,
    template: Option<String>,
    fonts: Fonts,
    used: usize,
    credit: TemporaryCpu,
}
fn provider(body: &[u8]) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Catalogue {
        tiles: Vec<String>,
        maxzoom: u8,
        minzoom: u8,
    }
    let data: Catalogue = serde_json::from_slice(body)?;
    ensure!(
        data.maxzoom >= 14 && data.minzoom == 0,
        "poster source zoom"
    );
    let path = data.tiles.first().context("missing poster tile template")?;
    let version = path
        .strip_prefix(ROOT)
        .and_then(|s| s.strip_prefix('/'))
        .and_then(|s| s.strip_suffix("/{z}/{x}/{y}.pbf"))
        .context("poster tile template origin")?;
    ensure!(
        (1..=64).contains(&version.len())
            && version
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'),
        "poster source version"
    );
    Ok(format!("{ROOT}/{version}"))
}
async fn fetch(client: &reqwest::Client, url: &str, limit: usize) -> Result<Vec<u8>> {
    let mut r = client.get(url).send().await?;
    ensure!(r.status().is_success(), "poster status {}", r.status());
    ensure!(
        r.content_length().is_none_or(|n| n <= limit as u64),
        "poster encoded length"
    );
    let mut data = Vec::with_capacity(r.content_length().unwrap_or(0) as usize);
    while let Some(b) = r.chunk().await? {
        ensure!(b.len() <= limit - data.len(), "poster read limit");
        if data.len() + b.len() > data.capacity() {
            let target = (data.len() + b.len()).next_power_of_two().min(limit);
            data.try_reserve_exact(target - data.len())?;
        }
        data.extend_from_slice(&b);
    }
    ensure!(!data.is_empty(), "empty poster reply");
    Ok(data)
}
/// A pan or close invalidates the whole view, including requests already
/// waiting for headers. Drop those futures without losing the tile store.
async fn current<T>(
    cancelled: &AtomicBool,
    request: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    ensure!(!cancelled.load(Ordering::Acquire), "poster superseded");
    tokio::pin!(request);
    loop {
        tokio::select! {
            result = &mut request => return result,
            () = tokio::time::sleep(Duration::from_millis(32)) => {
                ensure!(!cancelled.load(Ordering::Acquire), "poster superseded");
            }
        }
    }
}
async fn load_fonts(
    client: &reqwest::Client,
    cancelled: &AtomicBool,
    fonts: &mut Fonts,
    pages: Vec<(usize, usize)>,
) -> Result<()> {
    async fn part(client: &reqwest::Client, face: usize, page: usize) -> Result<Vec<u8>> {
        let url = format!(
            "https://tiles.openfreemap.org/fonts/Noto%20Sans%20{}/{}-{}.pbf",
            STACKS[face],
            page * 256,
            page * 256 + 255
        );
        fetch(client, &url, 524288).await
    }
    let pending: Vec<_> = pages
        .into_iter()
        .filter(|&(face, page)| !fonts.loaded(face, page))
        .collect();
    for group in pending.chunks(3) {
        ensure!(!cancelled.load(Ordering::Acquire), "poster superseded");
        let request = |i: usize| async move {
            let Some(&(face, page)) = group.get(i) else {
                return Ok(None);
            };
            part(client, face, page)
                .await
                .map(|data| Some((face, page, data)))
        };
        let (a, b, c) = tokio::try_join!(request(0), request(1), request(2))?;
        for (face, page, data) in [a, b, c].into_iter().flatten() {
            fonts.decode(face, page, &data)?;
        }
    }
    Ok(())
}
impl Store {
    fn load(
        &mut self,
        rt: Handle,
        plan: Plan,
        cancelled: &AtomicBool,
        mut credit: TemporaryCpu,
    ) -> Result<Published> {
        let client = reqwest::Client::builder()
            .user_agent(concat!(
                "StreetsOfPrague-Native/",
                env!("CARGO_PKG_VERSION")
            ))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()?;
        if self.template.is_none() {
            self.template = Some(provider(
                &rt.block_on(current(cancelled, fetch(&client, ROOT, 128 * 1024)))?,
            )?);
        }
        let root = self.template.as_ref().unwrap();
        let width = if credit.bytes() >= plan.worker_bytes(2) {
            3
        } else {
            1
        };
        let tiles = plan.tiles.clone();
        let mut builder = Builder::new(plan);
        for group in tiles.chunks(width) {
            let client = &client;
            let rows = &self.rows;
            let request = |i: usize| async move {
                let Some(&key) = group.get(i) else {
                    return Ok(None);
                };
                if rows.iter().any(|(id, _)| *id == key) {
                    return Ok(None);
                }
                let Key(z, x, y) = key;
                fetch(client, &format!("{root}/{z}/{x}/{y}.pbf"), MAX_TILE)
                    .await
                    .map(Some)
            };
            let (a, b, c) = rt.block_on(current(cancelled, async {
                tokio::try_join!(request(0), request(1), request(2))
            }))?;
            let mut replies = [a, b, c];
            // Protect later hits in this group before inserting any misses.
            // No cache mutation on transport failure or cancellation.
            for (&key, data) in group.iter().zip(&mut replies) {
                if data.is_none() {
                    let i = self
                        .rows
                        .iter()
                        .position(|(id, _)| *id == key)
                        .context("poster cache order")?;
                    let (_, bytes) = self.rows.remove(i).unwrap();
                    self.used -= bytes.capacity();
                    *data = Some(bytes);
                }
            }
            for (&key, data) in group.iter().zip(replies) {
                let data = data.context("poster group missing tile")?;
                if !cancelled.load(Ordering::Acquire) {
                    builder.add(key, &data)?;
                }
                while self.used + data.capacity() > CACHE || self.rows.len() >= 128 {
                    let (_, removed) =
                        self.rows.pop_front().context("poster data exceeds cache")?;
                    self.used -= removed.capacity();
                }
                self.used += data.capacity();
                self.rows.push_back((key, data));
            }
        }
        ensure!(!cancelled.load(Ordering::Acquire), "poster superseded");
        let pages = builder.font_pages()?;
        rt.block_on(current(
            cancelled,
            load_fonts(&client, cancelled, &mut self.fonts, pages),
        ))?;
        ensure!(!cancelled.load(Ordering::Acquire), "poster superseded");
        let pixels = Arc::new(builder.finish(&self.fonts)?);
        credit.shrink_to(pixels.rgba.capacity() + pixels.names.retained_bytes() + 4096)?;
        Ok(Published { pixels, credit })
    }
}
impl Maps {
    pub(super) fn ready(&self, view: View) -> Option<&Arc<Sheet>> {
        self.ready
            .as_ref()
            .filter(|p| p.pixels.view == view)
            .map(|p| &p.pixels)
    }
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"loading":self.pending.is_some(),"error":self.error,
            "tiles":self.ready.as_ref().map(|p|p.pixels.tiles),"features":self.ready.as_ref().map(|p|p.pixels.features),"labels":self.ready.as_ref().map(|p|p.pixels.labels),
            "font_bytes":self.cache.as_ref().map(|s|s.fonts.retained_bytes()),"cache_bytes":self.cache.as_ref().map(|s|s.used),"sheet_bytes":self.ready.as_ref().map(|p|p.credit.bytes())})
    }
    pub(super) fn refresh(
        &mut self,
        view: View,
        projection: &LocalProjection,
        rt: &Runtime,
        cache: &Cache<PreparedTile>,
    ) {
        let now = Instant::now();
        if self.wanted.is_none_or(|(v, _)| v != view) {
            self.wanted = Some((view, now));
            self.retry = None;
            self.error = None;
            if let Some(job) = &self.pending {
                job.cancelled.store(true, Ordering::Release);
            }
            self.ready = None;
        }
        if let Some(req) = &self.pending {
            let cancelled = req.cancelled.load(Ordering::Acquire);
            match req.rx.try_recv() {
                Ok((store, result)) => {
                    if cache.owns_temporary_cpu(&store.credit) {
                        self.cache = Some(store);
                        if !cancelled {
                            match result {
                                Ok(p) if p.pixels.view == view => {
                                    self.ready = Some(p);
                                    self.error = None;
                                    self.retry = None;
                                }
                                Ok(_) => {}
                                Err(e) => {
                                    self.error = Some(format!("{e:#}"));
                                    self.retry = Some(now + Duration::from_secs(30));
                                }
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("poster worker disconnected".to_owned());
                    self.retry = Some(now + Duration::from_secs(30));
                }
            }
            self.pending = None;
        }
        if self
            .cache
            .as_ref()
            .is_some_and(|s| !cache.owns_temporary_cpu(&s.credit))
        {
            self.cache = None;
            self.ready = None;
        }
        if self.ready(view).is_some()
            || self.retry.is_some_and(|at| at > now)
            || now.duration_since(self.wanted.unwrap().1) < Duration::from_millis(180)
        {
            return;
        }
        let plan = match Plan::new(projection, view) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(e.to_string());
                self.retry = Some(now + Duration::from_secs(1));
                return;
            }
        };
        // Keep the paid serial path when two extra responses would displace
        // the tile store. Acquire both credits before starting any request.
        let mut store = if let Some(s) = self.cache.take() {
            s
        } else {
            let Some(credit) = cache.reserve_temporary_cpu(CACHE + 4 * 1024 * 1024) else {
                self.error = Some("waiting for map cache memory".into());
                self.retry = Some(now + Duration::from_secs(1));
                return;
            };
            Store {
                rows: VecDeque::with_capacity(128),
                template: None,
                fonts: Fonts::default(),
                used: 0,
                credit,
            }
        };
        let concurrent = if plan.tiles.len() > 1 {
            cache.reserve_temporary_cpu(plan.worker_bytes(2))
        } else {
            None
        };
        let Some(credit) = concurrent.or_else(|| cache.reserve_temporary_cpu(plan.worker_bytes(0)))
        else {
            self.cache = Some(store);
            self.error = Some("waiting for poster worker memory".into());
            self.retry = Some(now + Duration::from_secs(1));
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        self.pending = Some(Request {
            rx,
            cancelled: cancelled.clone(),
        });
        let handle = rt.handle().clone();
        rt.spawn_blocking(move || {
            let result = store.load(handle, plan, &cancelled, credit);
            let _ = tx.send((store, result));
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "public Source tile service and production async request"]
    fn source_service_keeps_the_matching_pan_and_releases_memory() {
        use sop_world::streaming::Budget;
        let projection = LocalProjection::new([14.2, 49.9, 14.7, 50.2]).unwrap();
        let centre = projection.to_local(14.406, 50.075).unwrap();
        let cache = Cache::<PreparedTile>::new(Budget {
            cpu_bytes: 384 * 1024 * 1024,
            ..Default::default()
        })
        .unwrap();
        let before = cache.counts().cpu_bytes;
        let rt = Runtime::new().unwrap();
        let mut maps = Maps::default();
        let mut view = View {
            centre,
            size: [920, 470],
            pixels_per_metre: 0.66,
            dpr: 1.,
        };
        let until = Instant::now() + Duration::from_secs(60);
        for dx in [0., 12.] {
            view.centre[0] += dx;
            assert!(maps.ready(view).is_none());
            loop {
                maps.refresh(view, &projection, &rt, &cache);
                assert!(
                    maps.error.is_none() && Instant::now() < until,
                    "{}",
                    maps.status()
                );
                if let Some(sheet) = maps.ready(view) {
                    assert!(sheet.features > 100 && sheet.tiles > 0 && sheet.labels > 0);
                    assert_eq!(sheet.rgba.len(), 920 * 470 * 4);
                    eprintln!("{}", maps.status());
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        drop(maps);
        assert_eq!(cache.counts().cpu_bytes, before);
    }
    #[tokio::test]
    async fn superseded_requests_cancel_without_waiting_for_the_service() {
        let cancelled = AtomicBool::new(false);
        let pending = async {
            cancelled.store(true, Ordering::Release);
            std::future::pending::<Result<()>>().await
        };
        let result = tokio::time::timeout(Duration::from_secs(2), current(&cancelled, pending))
            .await
            .unwrap();
        assert_eq!(result.unwrap_err().to_string(), "poster superseded");
    }
    #[tokio::test]
    async fn redirected_tile_bytes_never_enter_the_paid_map_cache() -> Result<()> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/tile", server.local_addr()?);
        let replies = tokio::spawn(async move {
            for status in ["302 Found", "200 OK"] {
                let (mut socket, _) = server.accept().await.unwrap();
                let mut request = [0; 2048];
                let mut received = 0;
                while !request[..received].ends_with(b"\r\n\r\n") {
                    let n = socket.read(&mut request[received..]).await.unwrap();
                    assert!(n > 0);
                    received += n;
                }
                socket
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Length: 3\r\nConnection: close\r\n\r\npbf"
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
            }
        });
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(2))
            .build()?;
        assert!(
            fetch(&client, &url, 3)
                .await
                .unwrap_err()
                .to_string()
                .contains("302")
        );
        assert_eq!(fetch(&client, &url, 3).await?, b"pbf");
        replies.await?;
        Ok(())
    }
    #[test]
    fn only_source_edition_can_supply_tile_paths() {
        for (root, valid) in [
            (
                "https://tiles.openfreemap.org/planet/20261122_124456_pt",
                true,
            ),
            ("https://tiles.openfreemap.org/planet/..", false),
            ("https://other.invalid/planet/x", false),
        ] {
            let data = serde_json::json!({"tiles":[format!("{root}/{{z}}/{{x}}/{{y}}.pbf")],"minzoom":0,"maxzoom":14});
            assert_eq!(provider(data.to_string().as_bytes()).is_ok(), valid);
        }
    }
}
