//! Actual range-backed, authenticated Source-prepared countryside assets.
use super::*;
use sop_world::countryside::{Extent,RANGE_BYTES,MANIFEST_BYTES,hex};
use std::{sync::Arc,mem::size_of};
use tokio::io::{AsyncSeekExt,SeekFrom};
#[derive(Clone)]
pub struct Country {base:Assets,prepared:Assets,pub(super) extent:Arc<Extent>}
pub struct RangeRead {pub bytes:Vec<u8>,pub total:u64}
impl Assets {
    pub(super) async fn http_range(client:&reqwest::Client, url:reqwest::Url, offset:u64,
        length:usize, expected:Option<&str>)->Result<(RangeRead,Option<String>)>{
        ensure!((1..=RANGE_BYTES).contains(&length),"archive range read bound");
        let end=offset.checked_add(length as u64).context("archive range overflow")?;
        let mut request=client.get(url).header(reqwest::header::RANGE,format!("bytes={offset}-{}",end-1)).header(reqwest::header::ACCEPT_ENCODING,"identity");
        if let Some(tag)=expected {request=request.header(reqwest::header::IF_MATCH,tag);}
        let mut response=request.send().await?;
        // A temporary gateway failure isn't a different archive. Classify
        // it before inspecting entity headers, retaining the pinned If-Match.
        if response.status().is_server_error() || response.status() == reqwest::StatusCode::REQUEST_TIMEOUT {
            response.error_for_status_ref()?;
        }
        ensure!(response.headers().get(reqwest::header::CONTENT_ENCODING)
            .is_none_or(|v|v.as_bytes().eq_ignore_ascii_case(b"identity")), "archive range encoding");
        let tag=response.headers().get(reqwest::header::ETAG)
            .and_then(|value|value.to_str().ok())
            .filter(|value|sop_world::countryside::archive::daily::strong_tag(value));
        ensure!(expected.is_none() || expected==tag, "daily PMTiles object changed");
        let tag=tag.map(str::to_owned);
        ensure!(response.status()==reqwest::StatusCode::PARTIAL_CONTENT,"archive server must honor bounded byte ranges");
        let header=response.headers().get(reqwest::header::CONTENT_RANGE).context("archive Content-Range absent")?.to_str()?;
        let (range,total)=header.strip_prefix("bytes ").and_then(|v|v.split_once('/')).context("archive Content-Range syntax")?;
        let (start,last)=range.split_once('-').context("archive Content-Range interval")?;let total:u64=total.parse()?;
        ensure!(start.parse::<u64>()?==offset&&last.parse::<u64>()?==end-1&&end<=total,"archive server returned a different range");
        ensure!(response.content_length().is_none_or(|n|n==length as u64),"archive range Content-Length differs");
        let mut bytes=Vec::with_capacity(length);while let Some(chunk)=response.chunk().await?{ensure!(bytes.len()+chunk.len()<=length,"archive range response exceeds exact bound");bytes.extend_from_slice(&chunk);}
        if bytes.len() != length {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "short HTTP archive range").into());
        }
        Ok((RangeRead{bytes,total},tag))
    }
    pub async fn read_range(&self,path:&str,offset:u64,length:usize)->Result<RangeRead>{
        validate_path(path)?;ensure!((1..=RANGE_BYTES).contains(&length),"archive range read bound");
        let end=offset.checked_add(length as u64).context("archive range overflow")?;
        match self {
            Self::Local(root)=>{
                let mut file=tokio::fs::File::open(root.join(path)).await?;let total=file.metadata().await?.len();
                ensure!(end<=total,"archive range outside actual file");file.seek(SeekFrom::Start(offset)).await?;
                let mut bytes=vec![0;length];file.read_exact(&mut bytes).await?;Ok(RangeRead{bytes,total})
            }
            Self::Http{base,client}=>{
                Self::http_range(client,base.join(path)?,offset,length,None).await.map(|(r,_)|r)
            }
            Self::Country(country)=>Box::pin(country.base.read_range(path,offset,length)).await,
            Self::Dynamic(country)=>Box::pin(country.base.read_range(path,offset,length)).await,
        }
    }
    pub async fn with_country(base:&str,cache:&str,archive:&str)->Result<Self>{
        ensure!(base.len()<=4096&&cache.len()<=4096&&archive.len()<=4096,"country transport path bound");
        let base=Self::new(base)?;let prepared=Self::new(cache)?;
        let attempts = crate::assets::retry::Attempts::default();
        let raw_index=attempts.read(|| base.read_bounded("index.json",8*1024*1024)).await?;
        let index=sop_world::MapIndex::decode(&raw_index)?;
        let encoded=attempts.read(|| prepared.read_bounded("manifest.json",MANIFEST_BYTES)).await?;
        let extent=Arc::new(Extent::prepare(&encoded,&raw_index,&index)?);
        let next=extent.recipe().inputs.iter().chain(&extent.recipe().elevation).map(|f|f.bytes).max().unwrap_or(0);
        ensure!(sop_world::streaming::checked_bytes([raw_index.capacity(),encoded.capacity(),index.retained_bytes()?,extent.retained_bytes()?,next.checked_mul(2).context("country dependency growth")?,2*RANGE_BYTES])?<=sop_world::countryside::PREPARATION_BYTES,"country actual cold owner/next IO overlap");
        drop(raw_index);drop(encoded);drop(index);
        // Validate every actual producer dependency before exposing the adapter.
        for input in &extent.recipe().inputs{let bytes=attempts.read(|| base.read_bounded(&input.path,input.bytes)).await?;input.check(&bytes)?;}
        for input in &extent.recipe().elevation{let bytes=attempts.read(|| prepared.read_bounded(&input.path,input.bytes)).await?;input.check(&bytes)?;}
        let (archive_source,name)=if archive.starts_with("http://")||archive.starts_with("https://"){
            let url=reqwest::Url::parse(archive)?;ensure!(url.query().is_none()&&url.fragment().is_none(),"archive URL query/fragment");
            let split=archive.rfind('/').context("archive URL path")?;(Self::new(&archive[..split])?,archive[split+1..].to_owned())
        }else{let p=std::path::Path::new(archive);(Self::new(p.parent().context("archive parent")?.to_str().context("archive parent UTF8")?)?,p.file_name().context("archive filename")?.to_str().context("archive filename UTF8")?.to_owned())};
        let header=attempts.read(|| archive_source.read_range(&name,0,127)).await?;
        ensure!(header.total==extent.recipe().archive.bytes&&header.bytes.starts_with(b"PMTiles\x03")&&header.bytes[97]==2&&header.bytes[98]==2&&header.bytes[99]==1,"actual Source PMTiles v3/gzip/MVT identity differs");
        for range in &extent.recipe().archive.ranges{
            let actual=attempts.read(|| archive_source.read_range(&name,range.offset,range.length)).await?;
            ensure!(actual.total==extent.recipe().archive.bytes&&hex(sop_world::asset_hash::sha256(&actual.bytes))==range.sha256,"actual archive dependency differs");
        }
        Ok(Self::Country(Box::new(Country{base,prepared,extent})))
    }
    /// Rebind the seed's SAME authenticated immutable recipe. Every later
    /// payload still has its exact hash checked before a worker sees it.
    pub fn from_prepared_country(base:&str,cache:&str,extent:Arc<Extent>)->Result<Self>{
        ensure!(base.len()<=4096&&cache.len()<=4096,"country source path bound");
        Ok(Self::Country(Box::new(Country{base:Self::new(base)?,prepared:Self::new(cache)?,extent})))
    }
    pub fn country_source_bytes()->usize{size_of::<Country>()+4*4096+128}
}
impl Country {
    pub(super) async fn read_bounded(&self,path:&str,limit:usize)->Result<Vec<u8>>{
        if let Some(file)=self.extent.file(path){
            ensure!(file.bytes<=limit,"country payload exceeds caller admission");let bytes=self.prepared.read_bounded(path,file.bytes).await?;file.check(&bytes)?;Ok(bytes)
        }else{self.base.read_bounded(path,limit).await}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn daily_ranges_require_the_original_strong_validator() -> Result<()> {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = reqwest::Url::parse(&format!("http://{}/daily.pmtiles", listener.local_addr()?))?;
        let server = tokio::spawn(async move {
            for tag in [r#""a""#, r#""b""#, r#"W/"a""#, ""] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut lines = BufReader::new(&mut socket).lines();
                let mut matched = false;
                while let Some(line) = lines.next_line().await.unwrap() {
                    if line.is_empty() { break; }
                    matched |= line.eq_ignore_ascii_case("if-match: \"a\"");
                }
                assert!(matched);
                let response = format!("HTTP/1.1 206 Partial Content\r\nETag: {tag}\r\nContent-Range: bytes 4-6/10\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc");
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let client = reqwest::Client::builder().no_proxy().build()?;
        for valid in [true, false, false, false] {
            let result = Assets::http_range(&client, url.clone(), 4, 3, Some(r#""a""#)).await;
            assert_eq!(result.is_ok(), valid);
        }
        server.await?;
        Ok(())
    }
    #[tokio::test]
    async fn exact_http_ranges_reject_whole_and_foreign_responses()->Result<()>{
        use tokio::io::AsyncWriteExt;
        let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let source=Assets::new(&format!("http://{}/",listener.local_addr()?))?;
        let server=tokio::spawn(async move{
            for response in ["HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n","HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 4-6/10\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc","HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc","HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 5-7/10\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc"]{
                let(mut socket,_)=listener.accept().await.unwrap();let mut request=[0;4096];let n=socket.read(&mut request).await.unwrap();let request=String::from_utf8_lossy(&request[..n]).to_ascii_lowercase();assert!(request.contains("range: bytes=4-6\r\n"));assert!(request.contains("accept-encoding: identity\r\n"));socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let attempts=crate::assets::retry::Attempts::default();
        let actual=attempts.read(|| source.read_range("country.pmtiles",4,3)).await?;assert_eq!(actual.bytes,b"abc");assert_eq!(actual.total,10);
        assert!(source.read_range("country.pmtiles",4,3).await.is_err());assert!(source.read_range("country.pmtiles",4,3).await.is_err());server.await?;Ok(())
    }
    #[tokio::test]
    #[ignore="requires SOP_COUNTRY_DATA/CACHE/ARCHIVE genuine prepared Source corridor"]
    async fn actual_corridor_archive_ground_capture_and_navigation()->Result<()>{
        use sop_world::{MapIndex,streaming::{Coverage,TileId},tile_job::TileBytes};
        let data=std::env::var("SOP_COUNTRY_DATA")?;let cache=std::env::var("SOP_COUNTRY_CACHE")?;let archive=std::env::var("SOP_COUNTRY_ARCHIVE")?;
        let source=Assets::with_country(&data,&cache,&archive).await?;
        let index=Arc::new(MapIndex::fetch(&source).await?);let original=MapIndex::decode(&source.read("index.json").await?)?;
        assert_eq!(index.size,original.size);assert_eq!(index.tiles,original.tiles);assert_eq!(index.area,original.area);assert_eq!(index.origin,original.origin);
        let coverage=Coverage::new(&index);assert!(coverage.matches_index(&index));assert_eq!(index.effective_grid(),[7,5]);
        assert_eq!(coverage.at([746.07,278.31]),Some(TileId(5,3)));
        let context=Arc::new(sop_world::tile_sources::TileSources::fetch(&source).await?);
        for id in [TileId(4,2),TileId(5,2),TileId(5,3),TileId(6,3)]{
            let bytes=TileBytes::fetch(&source,&index,id).await?.with_source_ground();
            let prepared=bytes.build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(context.clone()),&[],None,true,||false)?;
            assert!(prepared.world.source_ground);assert!(Arc::ptr_eq(&prepared.world.index,&index));
            let navigation=prepared.navigation.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?;assert!(!navigation.walk.is_empty());
            let capture=prepared.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual Source capture")?;assert_eq!(capture.tile(),id);assert_eq!(capture.bounds(),index.tile_bounds(id).unwrap());
            assert!(prepared.sound.is_ok());
            let point=[746.07,278.31];if id==TileId(5,3){assert!(prepared.world.ground(point[0],point[1]).is_finite());}
            eprintln!("actual country {id:?}: payload={} capture={:?}",prepared.cpu_budget_bytes,capture.stats());
        }
        let descriptor=source.countryside().unwrap();let raw=source.read("index.json").await?;let mut stale=raw.clone();stale.push(b' ');assert!(descriptor.check_index(&stale,&original).is_err());
        Ok(())
    }
}
