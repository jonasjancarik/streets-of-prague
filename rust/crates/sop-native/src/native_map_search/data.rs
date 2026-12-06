//! Source dev.ts lookup semantics, adapted to selecting the existing Native map.
//! No actor, route, HTTP, input clock or world readiness authority lives here.
use anyhow::{Result, ensure};
use serde::de::{MapAccess, Visitor};
use std::{fmt, mem::size_of};
pub const RAW_LIMIT: usize = 512 * 1024;
pub const NAME_LIMIT: usize = 16_384;
pub const LABEL_LIMIT: usize = 256;
pub const QUERY_LIMIT: usize = 256;
pub const LOCAL_HITS: usize = 8;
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
fn numeric(s: &str, places: usize) -> Option<f64> {
    let s = s
        .trim()
        .trim_end_matches(['°', 'N', 'S', 'E', 'W', 'n', 's', 'e', 'w'])
        .trim();
    let n = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = n.split_once('.')?;
    if !(1..=3).contains(&whole.len())
        || frac.len() < places
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    s.trim_end_matches('°')
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}
fn pair(q: &str, places: usize) -> Option<[f64; 2]> {
    let parts = q.split([',', ';']).map(str::trim).collect::<Vec<_>>();
    let (a, b) = if parts.len() == 2 {
        (numeric(parts[0], places)?, numeric(parts[1], places)?)
    } else {
        let mut p = q.split_whitespace();
        let a = numeric(p.next()?, places)?;
        let b = numeric(p.next()?, places)?;
        if p.next().is_some() {
            return None;
        }
        (a, b)
    };
    Some(if a >= b { [a, b] } else { [b, a] })
}
/// Source `new URL(q).searchParams.get(key)` (first value): Native's URL
/// parser; the browser host (wasm32) uses the page's own URL, as Source does.
#[cfg(not(target_arch = "wasm32"))]
fn link_params(q: &str) -> Option<impl Fn(&str) -> Option<String>> {
    let url = reqwest::Url::parse(q).ok()?;
    Some(move |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    })
}
#[cfg(target_arch = "wasm32")]
fn link_params(q: &str) -> Option<impl Fn(&str) -> Option<String>> {
    let params = web_sys::Url::new(q).ok()?.search_params();
    Some(move |key: &str| params.get(key))
}
/// Source latitude,longitude ordering; returned longitude,latitude is explicit.
pub fn coordinates(q: &str) -> Option<[f64; 2]> {
    let mut query = q.trim().to_owned();
    let at = query.find('@').and_then(|at| {
        let mut p = query[at + 1..].split(',');
        let lat = numeric(p.next()?, 1)?;
        let lon = p
            .next()?
            .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .next()?;
        Some([lat, numeric(lon, 1)?])
    });
    let geo = if let Some(p) = at {
        p
    } else if query.starts_with("http:") || query.starts_with("https:") {
        let get = link_params(&query)?;
        let x = get("x").and_then(|v| v.parse::<f64>().ok());
        let y = get("y").and_then(|v| v.parse::<f64>().ok());
        if let Some((x, y)) = x.zip(y) {
            [y, x]
        } else {
            query = get("query")
                .or_else(|| get("q"))
                .or_else(|| get("viewpoint"))?;
            pair(&query, 3)?
        }
    } else {
        pair(&query, 3)?
    };
    let [lat, lon] = geo;
    (lat.is_finite()
        && lon.is_finite()
        && (-90. ..=90.).contains(&lat)
        && (-180. ..=180.).contains(&lon))
    .then_some([lon, lat])
}
