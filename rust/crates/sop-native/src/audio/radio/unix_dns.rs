//! Run the host's normal address lookup in a short-lived copy of the player.
//! getaddrinfo can outlive a dropped reqwest future. Here cancellation owns
//! the child until it has been reaped. No Tokio blocking lookup, station
//! URL, media data, game initialization or save path enters the helper.
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, ToSocketAddrs},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

const ARG: &str = "--sop-service-resolver";
const NAME: usize = 253;
const PER_FAMILY: usize = 16;
// One family tag, address octets and, for v6, the scope. Both pipe
// directions fit even the POSIX minimum pipe capacity before waiting.
const REPLY: usize = PER_FAMILY * (5 + 21);
const _: () = assert!(REPLY <= 512 && NAME <= 512);
#[derive(Default)]
struct Pool {
    pending: AtomicUsize,
    refused: AtomicUsize,
}
static LIVE: std::sync::LazyLock<Pool> = std::sync::LazyLock::new(Pool::default);
static DATA: std::sync::LazyLock<Pool> = std::sync::LazyLock::new(Pool::default);

#[derive(Debug)]
pub(super) struct Capacity;
impl std::fmt::Display for Capacity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("host service DNS pending limit")
    }
}
impl std::error::Error for Capacity {}
pub struct Stats {
    pub pending: usize,
    pub refused: usize,
}

fn hostname(bytes: &[u8]) -> io::Result<&str> {
    if bytes.is_empty()
        || bytes.len() > NAME
        || !bytes
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'.' | b'-'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "service DNS hostname",
        ));
    }
    std::str::from_utf8(bytes).map_err(io::Error::other)
}

fn encode(addresses: impl Iterator<Item = SocketAddr>) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(REPLY);
    let (mut v4, mut v6) = (0, 0);
    for addr in addresses.take(256) {
        match addr {
            SocketAddr::V4(a) if v4 < PER_FAMILY => {
                out.push(4);
                out.extend(a.ip().octets());
                v4 += 1;
            }
            SocketAddr::V6(a) if v6 < PER_FAMILY => {
                out.push(6);
                out.extend(a.ip().octets());
                out.extend(a.scope_id().to_be_bytes());
                v6 += 1;
            }
            _ => {}
        }
    }
    if out.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    Ok(out)
}

fn decode(mut data: &[u8]) -> io::Result<Addrs> {
    let mut out = Vec::with_capacity(PER_FAMILY * 2);
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid system DNS response");
    if data.is_empty() || data.len() > REPLY {
        return Err(invalid());
    }
    let (mut v4, mut v6) = (0, 0);
    while let Some((&tag, body)) = data.split_first() {
        match tag {
            4 if v4 < PER_FAMILY => {
                let (ip, rest) = body.split_first_chunk::<4>().ok_or_else(invalid)?;
                out.push(SocketAddr::new(Ipv4Addr::from(*ip).into(), 0));
                v4 += 1;
                data = rest;
            }
            6 if v6 < PER_FAMILY => {
                let (ip, rest) = body.split_first_chunk::<16>().ok_or_else(invalid)?;
                let (scope, rest) = rest.split_first_chunk::<4>().ok_or_else(invalid)?;
                out.push(SocketAddr::V6(SocketAddrV6::new(
                    Ipv6Addr::from(*ip),
                    0,
                    0,
                    u32::from_be_bytes(*scope),
                )));
                v6 += 1;
                data = rest;
            }
            _ => return Err(invalid()),
        }
    }
    Ok(Box::new(out.into_iter()))
}

pub(crate) fn helper() -> Option<io::Result<()>> {
    let mut args = std::env::args_os().skip(1);
    if args.next()?.as_os_str() != ARG || args.next().is_some() {
        return None;
    }
    Some((|| {
        let mut bytes = [0u8; NAME + 1];
        let mut input = io::stdin().lock().take(bytes.len() as u64);
        let mut n = 0;
        while n < bytes.len() {
            let read = input.read(&mut bytes[n..])?;
            if read == 0 {
                break;
            }
            n += read;
        }
        let name = hostname(&bytes[..n])?;
        let reply = encode((name, 0).to_socket_addrs()?)?;
        let mut stdout = io::stdout().lock();
        stdout.write_all(&reply)?;
        stdout.flush()
    })())
}

struct Query(Option<Child>, &'static Pool);
impl Query {
    fn reserve(pool: &'static Pool) -> io::Result<Self> {
        // One system lookup covers both address families. Match the two
        // simultaneous A/AAAA pairs admitted by the Windows owner.
        if pool
            .pending
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < 2).then_some(n + 1)
            })
            .is_err()
        {
            pool.refused.fetch_add(1, Ordering::Relaxed);
            return Err(io::Error::new(io::ErrorKind::WouldBlock, Capacity));
        }
        Ok(Self(None, pool))
    }
    async fn lookup(mut self, name: &str) -> io::Result<Addrs> {
        let child = self.0.insert(
            Command::new(std::env::current_exe()?)
                .arg(ARG)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()?,
        );
        child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("resolver input"))?
            .write_all(name.as_bytes())?;
        let start = std::time::Instant::now();
        let status = loop {
            if start.elapsed() >= Duration::from_secs(10) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if let Some(done) = child.try_wait()? {
                break done;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        let mut child = self.0.take().expect("reaped resolver");
        if !status.success() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let mut data = Vec::with_capacity(REPLY + 1);
        child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("resolver output"))?
            .take((REPLY + 1) as u64)
            .read_to_end(&mut data)?;
        decode(&data)
    }
}
impl Drop for Query {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            if let Err(error) = child.wait() {
                tracing::warn!(%error,"DNS helper reap failed, retaining capacity");
                return;
            }
        }
        self.1.pending.fetch_sub(1, Ordering::Release);
    }
}

#[derive(Clone)]
pub struct Resolver(&'static Pool);
impl Default for Resolver {
    fn default() -> Self {
        Self::new()
    }
}
impl Resolver {
    pub fn new() -> Self {
        Self(&LIVE)
    }
    pub fn data() -> Self {
        Self(&DATA)
    }
    pub fn stats(&self) -> Stats {
        Stats {
            pending: self.0.pending.load(Ordering::Acquire),
            refused: self.0.refused.load(Ordering::Relaxed),
        }
    }
}
impl Resolve for Resolver {
    fn resolve(&self, name: Name) -> Resolving {
        let pool = self.0;
        Box::pin(async move {
            let name = hostname(name.as_str().as_bytes())?;
            Ok(Query::reserve(pool)?.lookup(name).await?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_addresses_preserve_system_order_and_scope() {
        let a = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 18));
        let b = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0);
        let wire = encode([a, b].into_iter().cycle()).unwrap();
        assert_eq!(wire.len(), REPLY);
        assert!(decode(&wire[..REPLY - 1]).is_err());
        assert_eq!(
            decode(&wire).unwrap().collect::<Vec<_>>(),
            [a, b].repeat(PER_FAMILY)
        );
        assert!(decode(&[]).is_err());
        assert!(hostname(b"example.invalid").is_ok());
        assert!(hostname(b"https://bad.invalid/").is_err());
        assert!(hostname(&[b'x'; NAME + 1]).is_err());
    }
}
