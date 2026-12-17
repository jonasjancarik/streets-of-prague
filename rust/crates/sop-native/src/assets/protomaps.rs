//! src/data.ts liveCountrysideUrl, using the two upstream HTTPS origins
//! behind the Source development proxy. No build lookup on ordinary starts.
use super::{Assets, archive};
use anyhow::{Context, Result, ensure};
use reqwest::Url;

const CATALOGUE: &str = "https://build-metadata.protomaps.dev/";
const OBJECTS: &str = "https://build.protomaps.com/";
pub(super) const SELECTOR: &str = "protomaps:live";

fn origin(url: &str) -> Result<Assets> {
    Ok(Assets::Http {
        base: Url::parse(url)?,
        client: sop_native::http_client()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(30))
            .build()?,
    })
}

fn latest(data: &[u8]) -> Result<String> {
    // Consume a single record at a time. Ignore unrelated catalogue entries
    // and never resolve a URL or path supplied by a catalogue record.
    struct Latest;
    impl<'de> serde::de::Visitor<'de> for Latest {
        type Value = Option<String>;
        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("Protomaps daily build list")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut best: Option<String> = None;
            while let Some(record) = seq.next_element::<serde_json::Value>()? {
                if let Some(key) = record.get("key").and_then(|v| v.as_str())
                    && archive::daily::dated_key(key)
                    && best.as_deref().is_none_or(|last| key > last) {
                    best = Some(key.to_owned());
                }
            }
            Ok(best)
        }
    }
    let mut json = serde_json::Deserializer::from_slice(data);
    let key = serde::Deserializer::deserialize_seq(&mut json, Latest)?;
    json.end()?;
    key.context("Protomaps lists no daily builds")
}

pub(super) fn rebind(key: &str) -> Result<(Assets, String)> {
    ensure!(archive::daily::dated_key(key), "daily archive key changed");
    Ok((origin(OBJECTS)?, key.to_owned()))
}

pub(super) async fn range(assets:&Assets, key:&str, offset:u64, len:usize, tag:Option<&str>)
    -> Result<(super::super::countryside::RangeRead, String)> {
    let Assets::Http {base, client} = assets else {anyhow::bail!("daily HTTPS transport absent")};
    ensure!(base.as_str()==OBJECTS && archive::daily::dated_key(key), "daily object identity");
    let (read,actual) = Assets::http_range(client,base.join(key)?,offset,len,tag).await?;
    Ok((read,actual.context("daily range requires strong ETag")?))
}

pub(super) async fn open(attempts: &crate::assets::retry::Attempts) -> Result<(Assets, String, archive::Opened)> {
    let catalogue = origin(CATALOGUE)?;
    let key = latest(&attempts.read(|| catalogue.read_bounded("builds.json",512*1024)).await?)?;
    let (assets, name) = rebind(&key)?;
    let (first,tag) = attempts.read(|| range(&assets,&key,0,127,None)).await?;
    let header = archive::Header::decode(&first.bytes,first.total)?;
    let (metadata,_) = attempts.read(|| range(&assets,&key,header.metadata[0],header.metadata[1] as usize,Some(&tag))).await?;
    let (root,_) = attempts.read(|| range(&assets,&key,header.root[0],header.root[1] as usize,Some(&tag))).await?;
    ensure!(first.total==metadata.total && first.total==root.total,"daily archive length changed");
    let opened = archive::Daily::open(&key,&tag,first.total,&first.bytes,&metadata.bytes,&root.bytes)?;
    Ok((assets,name,opened))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_dated_object_ignores_order_and_non_keys() {
        let list = br#"[{"key":"20261215.pmtiles"},null,{"key":"../20261231.pmtiles"},
            {"key":"20261216.pmtiles"},{"key":123},{"key":"20261201.pmtiles"}]"#;
        assert_eq!(latest(list).unwrap(),"20261216.pmtiles");
        assert!(latest(br#"[{"key":"https://example.invalid/20261216.pmtiles"}]"#).is_err());
        assert!(latest(b"[]").is_err());
        assert!(latest(b"{}").is_err());
    }
}

// One cache per admitted daily archive. Workers share exact object ranges,
// never an offset from another session. No lock is held across an await.
use sop_world::streaming::{Cache,TemporaryCpu};
use std::sync::{Arc,Mutex};
use std::collections::VecDeque;
const SLOTS:usize=256;

#[derive(Default)]
struct Pages {
    data:VecDeque<(u64,Vec<u8>)>,
    used:usize,
}
impl Pages {
    fn get(&mut self, offset:u64, len:usize)->Option<Vec<u8>> {
        let i=self.data.iter().position(|(start,b)|*start==offset && b.len()==len)?;
        let page=self.data.remove(i)?;
        self.data.push_front(page);
        Some(self.data.front()?.1.clone())
    }
    fn put(&mut self, offset:u64, bytes:&[u8], limit:usize) {
        if bytes.is_empty() || bytes.len()>limit
            || self.data.iter().any(|(s,b)|*s==offset && b.len()==bytes.len()) {return;}
        while self.data.len()>=SLOTS || self.used>limit-bytes.len() {
            let Some((_,old))=self.data.pop_back() else {return};
            self.used-=old.capacity();
        }
        let page=bytes.to_vec();
        self.used+=page.capacity();
        self.data.push_front((offset,page));
    }
}

pub(super) struct Ranges {
    pages:Mutex<Pages>,
    limit:usize,
    _credit:TemporaryCpu,
}
impl Ranges {
    pub(super) fn reserve<T>(cache:&Cache<T>)->Option<Arc<Self>> {
        let worker=sop_world::tile_job::physics_budget::WorkerBudget::Maximum.bytes();
        let base=size_of::<Self>()+2*size_of::<usize>()+SLOTS*size_of::<(u64,Vec<u8>)>();
        let limit=(cache.cpu_headroom().saturating_sub(worker+base)/8).min(8*1024*1024);
        if limit<256*1024 {return None;}
        let credit=cache.reserve_temporary_cpu(base+limit)?;
        let mut pages=Pages::default();
        pages.data.try_reserve_exact(SLOTS).ok()?;
        if pages.data.capacity()>SLOTS {return None;}
        Some(Arc::new(Self{pages:Mutex::new(pages),limit,_credit:credit}))
    }
    pub(super) fn get(&self,offset:u64,len:usize)->Option<Vec<u8>> {
        self.pages.lock().ok()?.get(offset,len)
    }
    pub(super) fn put(&self,offset:u64,bytes:&[u8]) {
        if let Ok(mut pages)=self.pages.lock() {pages.put(offset,bytes,self.limit);}
    }
}

#[cfg(test)]
mod range_tests {
    use super::*;
    #[test]
    fn exact_ranges_keep_hot_leaf_within_paid_bytes() {
        let mut pages=Pages::default();
        pages.put(9,b"abc",6);
        pages.put(12,b"def",6);
        assert!(pages.get(9,2).is_none());
        assert_eq!(pages.get(9,3).unwrap(),b"abc");
        pages.put(15,b"ghi",6);
        assert_eq!(pages.used,6);
        assert!(pages.get(12,3).is_none());
        assert_eq!(pages.get(9,3).unwrap(),b"abc");
        pages.put(7,b"oversize",6);
        assert_eq!(pages.used,6);
    }
}
