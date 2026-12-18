//! Source dev.ts lookup semantics, adapted to selecting the existing Native map.
//! No actor, route, HTTP transport, input clock or world readiness authority
//! lives here: the address request is built and its answer decoded here, but
//! each host owns its own transport (Native reqwest, browser fetch).
use anyhow::{Result, ensure};
use serde::de::{MapAccess, Visitor};
use std::{fmt, mem::size_of};
pub const RAW_LIMIT: usize = 512 * 1024;
pub const NAME_LIMIT: usize = 16_384;
pub const LABEL_LIMIT: usize = 256;
pub const QUERY_LIMIT: usize = 256;
pub const LOCAL_HITS: usize = 8;
/// Source dev.ts online address lookup (OpenStreetMap Nominatim).
pub const ADDRESS_ENDPOINT: &str = "https://nominatim.openstreetmap.org/search";
pub const ADDRESS_ATTRIBUTION: &str = "© OpenStreetMap contributors / Nominatim";
/// Source `fetch(url, { headers: { 'Accept-Language': 'cs' } })`.
pub const ADDRESS_LANGUAGE: &str = "cs";
/// Source `limit=6`; a longer answer is refused, never truncated.
pub const ADDRESS_HITS: usize = 6;
/// Encoded answer bound (Native's existing 64 KiB reply limit).
pub const ADDRESS_BODY: usize = 64 * 1024;
/// One request's prepaid stage: the encoded answer, the transient serde rows
/// (at most one per 37 encoded bytes, each with its strings, plus Vec growth),
/// the decoded hits and the request URL all fit well inside it.
pub const ADDRESS_STAGE: usize = 1024 * 1024;
/// At most one request per second and one in flight (Native `Rate`).
pub const ADDRESS_INTERVAL_MS: u64 = 1000;
/// Source dev.ts `bounded=${anywhere ? 0 : 1}`: an explicit choice of the
/// caller, never implied by an area. The viewbox is always the caller's
/// actual map bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Only inside the open map's own bounds (`bounded=1`).
    Map,
    /// Anywhere, nearby places first (`bounded=0`, the Source dev server).
    #[allow(
        dead_code,
        reason = "Source dev-server `anywhere` lookup; no Native or browser mode offers it yet"
    )]
    Anywhere,
}
/// One decoded Source address row: its first three display-name parts and its
/// longitude/latitude.
pub struct Address {
    pub label: Box<str>,
    pub point: [f64; 2],
}
/// application/x-www-form-urlencoded, byte for byte as Native's URL query
/// serializer (and the browser's URLSearchParams) write it.
fn form(out: &mut String, value: &str) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in value.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(char::from(b))
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(char::from(HEX[usize::from(b >> 4)]));
                out.push(char::from(HEX[usize::from(b & 15)]));
            }
        }
    }
}
/// The Source/Native address request: the same keys in the same order
/// (`format`, `limit`, `bounded`, `viewbox` west,north,east,south, `q`),
/// appended to an already validated endpoint's query.
pub fn address_url(
    endpoint: &str,
    [west, south, east, north]: [f64; 4],
    query: &str,
    reach: Reach,
) -> Result<String> {
    ensure!(
        query.len() <= QUERY_LIMIT
            && !query.chars().any(char::is_control)
            && [west, south, east, north].iter().all(|v| v.is_finite()),
        "geocoding request bound"
    );
    ensure!(
        endpoint.len() <= 512
            && (endpoint.starts_with("https://") || endpoint.starts_with("http://"))
            && !endpoint.contains('#'),
        "geocoding endpoint must be HTTP(S), without a fragment"
    );
    let mut url = String::with_capacity(endpoint.len() + 96 + 3 * query.len());
    url.push_str(endpoint);
    match endpoint.find('?') {
        None => url.push('?'),
        Some(at) if at + 1 == endpoint.len() => {}
        Some(_) => url.push('&'),
    }
    let viewbox = format!("{west},{north},{east},{south}");
    let bounded = match reach {
        Reach::Map => "1",
        Reach::Anywhere => "0",
    };
    let limit = ADDRESS_HITS.to_string();
    for (i, (key, value)) in [
        ("format", "jsonv2"),
        ("limit", limit.as_str()),
        ("bounded", bounded),
        ("viewbox", viewbox.as_str()),
        ("q", query),
    ]
    .into_iter()
    .enumerate()
    {
        if i > 0 {
            url.push('&');
        }
        url.push_str(key);
        url.push('=');
        form(&mut url, value);
    }
    Ok(url)
}
#[derive(serde::Deserialize)]
struct Row {
    lon: String,
    lat: String,
    display_name: String,
}
/// Native's answer rules: a JSON array of at most six rows, each with string
/// `lon`/`lat`/`display_name`, finite in-range coordinates and a bounded,
/// control-free label of its first three comma parts. Anything else is an
/// error of the whole answer (never a partial or substituted list).
pub fn decode_addresses(raw: &[u8]) -> Result<Vec<Address>> {
    ensure!(raw.len() <= ADDRESS_BODY, "geocoding encoded bound");
    let rows: Vec<Row> = serde_json::from_slice(raw)?;
    ensure!(rows.len() <= ADDRESS_HITS, "geocoding result count");
    let mut hits = Vec::with_capacity(rows.len());
    for row in rows {
        let point = [row.lon.parse::<f64>()?, row.lat.parse::<f64>()?];
        ensure!(
            point.iter().all(|v| v.is_finite())
                && (-180. ..=180.).contains(&point[0])
                && (-90. ..=90.).contains(&point[1]),
            "geocoding coordinate range"
        );
        let label = row
            .display_name
            .split(',')
            .take(3)
            .collect::<Vec<_>>()
            .join(",");
        ensure!(
            label.len() <= LABEL_LIMIT && !label.chars().any(char::is_control),
            "geocoding label bound/controls"
        );
        hits.push(Address {
            label: label.into_boxed_str(),
            point,
        });
    }
    Ok(hits)
}
pub struct Name {
    pub label: Box<str>,
    key: Box<str>,
    pub point: [f64; 2],
}
pub struct Names {
    pub rows: Vec<Name>,
}
/// Source NFD/combining-mark removal for the actual Czech/Latin street catalogue.
/// Other scalar values retain Unicode lowercase; no locale-dependent collation.
pub fn fold(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                '\u{0300}'..='\u{036f}' => return None,
                'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
                'č' | 'ć' | 'ç' | 'ĉ' | 'ċ' => 'c',
                'ď' => 'd',
                'é' | 'ě' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' => 'e',
                'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ĭ' | 'į' => 'i',
                'ľ' | 'ĺ' | 'ļ' => 'l',
                'ň' | 'ń' | 'ñ' | 'ņ' => 'n',
                'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ō' | 'ŏ' | 'ő' => 'o',
                'ř' | 'ŕ' | 'ŗ' => 'r',
                'š' | 'ś' | 'ş' | 'ŝ' => 's',
                'ť' | 'ţ' => 't',
                'ú' | 'ů' | 'ù' | 'û' | 'ü' | 'ū' | 'ŭ' | 'ű' | 'ų' => 'u',
                'ý' | 'ÿ' | 'ŷ' => 'y',
                'ž' | 'ź' | 'ż' => 'z',
                other => other,
            })
        })
        .collect()
}
struct Scan {
    count: usize,
    strings: usize,
}
struct Reader {
    keep: bool,
    capacity: usize,
}
struct Decoded {
    scan: Scan,
    rows: Vec<Name>,
}
impl<'de> Visitor<'de> for Reader {
    type Value = Decoded;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("the Source street-name object")
    }
    fn visit_map<A: MapAccess<'de>>(
        self,
        mut map: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut out = Decoded {
            scan: Scan {
                count: 0,
                strings: 0,
            },
            rows: Vec::with_capacity(if self.keep { self.capacity } else { 0 }),
        };
        while let Some((label, point)) = map.next_entry::<Box<str>, [f64; 2]>()? {
            if label.len() > LABEL_LIMIT
                || label.chars().any(char::is_control)
                || !point.iter().all(|n| n.is_finite())
                || out.scan.count == NAME_LIMIT
            {
                return Err(serde::de::Error::custom("Source street-name bound"));
            }
            let key = fold(&label).into_boxed_str();
            out.scan.count += 1;
            out.scan.strings = out
                .scan
                .strings
                .checked_add(label.len() + key.len())
                .ok_or_else(|| serde::de::Error::custom("Source name invoice overflow"))?;
            if self.keep {
                if out.rows.len() == out.rows.capacity() {
                    return Err(serde::de::Error::custom(
                        "Source names changed after invoice",
                    ));
                }
                out.rows.push(Name { label, key, point });
            }
        }
        Ok(out)
    }
}
fn read(raw: &[u8], keep: bool, capacity: usize) -> Result<Decoded> {
    ensure!(raw.len() <= RAW_LIMIT, "Source names encoded bound");
    let mut de = serde_json::Deserializer::from_slice(raw);
    let result = serde::de::Deserializer::deserialize_map(&mut de, Reader { keep, capacity })?;
    de.end()?;
    Ok(result)
}
pub fn invoice(raw: &[u8]) -> Result<(usize, usize)> {
    let scan = read(raw, false, 0)?.scan;
    Ok((
        scan.count,
        size_of::<Names>() + scan.count * size_of::<Name>() + scan.strings,
    ))
}
impl Names {
    pub fn decode(raw: &[u8], count: usize, paid: usize) -> Result<Self> {
        let out = Self {
            rows: read(raw, true, count)?.rows,
        };
        ensure!(
            out.retained_bytes() <= paid,
            "Source names actual retained invoice"
        );
        Ok(out)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.rows.capacity() * size_of::<Name>()
            + self
                .rows
                .iter()
                .map(|n| n.label.len() + n.key.len())
                .sum::<usize>()
    }
    /// Same Source prefix/UTF16-length/stable original-order ranking, eight hits.
    pub fn matches(&self, query: &str) -> [Option<usize>; LOCAL_HITS] {
        let q = fold(query.trim());
        let mut out = [None; LOCAL_HITS];
        if q.chars().count() < 2 {
            return out;
        }
        let rank = |i: usize| {
            let n = &self.rows[i];
            (!n.key.starts_with(&q), n.label.encode_utf16().count(), i)
        };
        for (i, n) in self.rows.iter().enumerate() {
            if !n.key.contains(&q) {
                continue;
            }
            let at = out
                .iter()
                .position(|v| v.is_none_or(|old| rank(i) < rank(old)));
            if let Some(at) = at {
                out.copy_within(at..LOCAL_HITS - 1, at + 1);
                out[at] = Some(i);
            }
        }
        out
    }
}
// Match dev.ts parseSpot: a decimal pair may have a degree sign,
// whitespace and one axis-specific compass letter after each number.
fn decimal(s: &str, places: usize) -> Option<(f64, &str)> {
    let (whole, rest) = s.strip_prefix('-').unwrap_or(s).split_once('.')?;
    if !(1..=3).contains(&whole.len()) || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits < places {
        return None;
    }
    let tail = &rest[digits..];
    let value = s[..s.len() - tail.len()].parse::<f64>().ok()?;
    Some((value, tail))
}

fn axis(s: &str, compass: [char; 4]) -> Option<(f64, &str)> {
    let (value, tail) = decimal(s.trim_start(), 3)?;
    let tail = tail.strip_prefix('°').unwrap_or(tail);
    // Keep whitespace when it is itself the separator between the numbers.
    Some((value, tail.trim_start().strip_prefix(compass).unwrap_or(tail)))
}

fn pair(q: &str) -> Option<[f64; 2]> {
    let (a, tail) = axis(q, ['N', 'S', 'n', 's'])?;
    let second = tail.trim_start().strip_prefix([',', ';']).or_else(|| {
        tail.starts_with(char::is_whitespace).then_some(tail)
    })?;
    let (b, tail) = axis(second, ['E', 'W', 'e', 'w'])?;
    tail.trim().is_empty().then_some(if a >= b { [a, b] } else { [b, a] })
}
/// Source `new URL(q).searchParams.get(key)` (first value): Native's URL
/// parser; the browser host (wasm32) uses the page's own URL, as Source does.
#[cfg(not(target_arch = "wasm32"))]
fn link_params(q: &str) -> Option<impl Fn(&str) -> Option<String> + use<>> {
    let url = reqwest::Url::parse(q).ok()?;
    Some(move |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    })
}
#[cfg(target_arch = "wasm32")]
fn link_params(q: &str) -> Option<impl Fn(&str) -> Option<String> + use<>> {
    let params = web_sys::Url::new(q).ok()?.search_params();
    Some(move |key: &str| params.get(key))
}
/// Source latitude,longitude ordering; returned longitude,latitude is explicit.
pub fn coordinates(q: &str) -> Option<[f64; 2]> {
    let mut query = q.trim().to_owned();
    let at = query.match_indices('@').find_map(|(at, _)| {
        let (lat, tail) = decimal(&query[at + 1..], 1)?;
        let (lon, _) = decimal(tail.strip_prefix(',')?, 1)?;
        Some([lat, lon])
    });
    let geo = if let Some(p) = at {
        p
    } else if query.starts_with("http:") || query.starts_with("https:") {
        let get = link_params(&query)?;
        let x = get("x").and_then(|v| v.trim().parse::<f64>().ok().filter(|n| n.is_finite()));
        let y = get("y").and_then(|v| v.trim().parse::<f64>().ok().filter(|n| n.is_finite()));
        if let Some((x, y)) = x.zip(y) {
            [y, x]
        } else {
            query = get("query")
                .or_else(|| get("q"))
                .or_else(|| get("viewpoint"))?;
            pair(&query)?
        }
    } else {
        pair(&query)?
    };
    let [lat, lon] = geo;
    (lat.is_finite()
        && lon.is_finite()
        && (-90. ..=90.).contains(&lat)
        && (-180. ..=180.).contains(&lon))
    .then_some([lon, lat])
}

#[test]
fn source_coordinate_separators_and_axis_letters() {
    for input in [
        "50.08730° N 14.42060° E",
        "50.08730 n ; 14.42060 e",
        "14.42060 50.08730",
        "https://example.org/@name/@50.08730,14.42060,18z",
    ] {
        assert_eq!(coordinates(input), Some([14.4206, 50.0873]), "{input}");
    }
    for input in ["50.08730E,14.42060N", "50.08730NN,14.42060", "50.08730N14.42060E"] {
        assert_eq!(coordinates(input), None, "{input}");
    }
}
