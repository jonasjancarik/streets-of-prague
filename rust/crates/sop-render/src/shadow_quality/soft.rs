//! Installed-shader adapter; immutable authored shader files stay intact.
//! Reads only the accepted WGSL entry/position declarations. The real fragment
//! builtin is passed through private invocation state, also in reflected passes.
use anyhow::{Context, Result, ensure};
use std::borrow::Cow;
pub(super) const MAX_SOURCE_BYTES: usize = 128 * 1024;
const MAX_ENTRIES: usize = 64;
const MAX_SYMBOLS: usize = 32;
const FILTER: &str = include_str!("soft.wgsl");
const MAX_ADAPTED_BYTES:usize=MAX_SOURCE_BYTES+2*MAX_ENTRIES*256+2*FILTER.len()+crate::sun_shadows::WGSL.len()+256;
const _:()=assert!(MAX_SOURCE_BYTES+2*MAX_ADAPTED_BYTES+MAX_SYMBOLS*256+super::portable::CPU_BYTES+(2*MAX_ENTRIES+1)*std::mem::size_of::<(usize,String)>()<super::SHADER_CPU_BYTES);
#[derive(Clone, Copy)]
pub(super) struct Token<'a> {
    pub(super) text: &'a str,
    start: usize,
    end: usize,
}
#[derive(Clone, Copy)]
pub(super) struct Tokens<'a> {
    source: &'a str,
    at: usize,
}
impl<'a> Tokens<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self { source, at: 0 }
    }
    pub(super) fn next(&mut self) -> Option<Token<'a>> {
        let b = self.source.as_bytes();
        loop {
            while self.at < b.len() && b[self.at].is_ascii_whitespace() {
                self.at += 1;
            }
            if b.get(self.at..self.at + 2) == Some(b"//") {
                while self.at < b.len() && b[self.at] != b'\n' {
                    self.at += 1;
                }
                continue;
            }
            if b.get(self.at..self.at + 2) == Some(b"/*") {
                self.at += 2;
                let mut depth = 1;
                while self.at < b.len() && depth > 0 {
                    if b.get(self.at..self.at + 2) == Some(b"/*") {
                        depth += 1;
                        self.at += 2;
                    } else if b.get(self.at..self.at + 2) == Some(b"*/") {
                        depth -= 1;
                        self.at += 2;
                    } else {
                        self.at += 1;
                    }
                }
                continue;
            }
            break;
        }
        if self.at >= b.len() {
            return None;
        }
        let start = self.at;
        self.at += 1;
        if b[start].is_ascii_alphabetic() || b[start] == b'_' {
            while self.at < b.len() && (b[self.at].is_ascii_alphanumeric() || b[self.at] == b'_') {
                self.at += 1;
            }
        }
        self.source.get(start..self.at).map(|text| Token {
            text,
            start,
            end: self.at,
        })
    }
    fn take(&mut self, want: &str) -> bool {
        let mut next = *self;
        if next.next().is_some_and(|t| t.text == want) {
            *self = next;
            true
        } else {
            false
        }
    }
    fn position(&mut self) -> bool {
        let mut next = *self;
        if next.take("@")
            && next.take("builtin")
            && next.take("(")
            && next.take("position")
            && next.take(")")
        {
            *self = next;
            true
        } else {
            false
        }
    }
}
type Symbol<'a> = Option<(&'a str, &'a str)>;
fn symbols(source: &str) -> Result<[Symbol<'_>; MAX_SYMBOLS]> {
    let mut out = [None; MAX_SYMBOLS];
    let mut len = 0;
    let mut t = Tokens::new(source);
    while let Some(token) = t.next() {
        if token.text != "struct" {
            continue;
        }
        let name = t.next().context("Source shader struct name")?.text;
        if !t.take("{") {
            continue;
        }
        let mut depth = 1;
        while depth > 0 {
            if depth == 1 && t.position() {
                let field = t.next().context("Source position field")?.text;
                ensure!(
                    len < out.len() && name.len() <= 64 && field.len() <= 64,
                    "Source shader position declarations bound"
                );
                out[len] = Some((name, field));
                len += 1;
            } else {
                let token = t.next().context("Source shader struct end")?;
                if token.text == "{" {
                    depth += 1;
                } else if token.text == "}" {
                    depth -= 1;
                }
            }
        }
    }
    Ok(out)
}
/// Shared pipeline specialization; not a runtime pixel branch.
pub(crate) const OVERRIDE:&str="SOURCE_SUN_SOFT_FILTER";
pub(crate) fn declare<'a>(source:Cow<'a,str>,soft:bool)->Result<Cow<'a,str>> {
    {
        // Use the existing allocation-free WGSL tokens so comments cannot
        // masquerade as an installed declaration or a leading directive.
        let mut scan=Tokens::new(&source);
        while let Some(token)=scan.next(){
            if token.text=="override"&&scan.next().is_some_and(|t|t.text==OVERRIDE){return Ok(source);}
        }
        // WGSL diagnostic/enable/requires directives must precede EVERY global
        // declaration. Keep the actual prelude and comments byte-for-byte.
        let mut tokens=Tokens::new(&source);let mut at=source.len();
        while let Some(token)=tokens.next(){
            if !matches!(token.text,"diagnostic"|"enable"|"requires"){at=token.start;break;}
            loop{if tokens.next().context("Source shader directive terminator")?.text==";"{break;}}
        }
        ensure!(source.len()<=MAX_ADAPTED_BYTES,"Source filter shader byte envelope");
        let prefix=if soft{"override SOURCE_SUN_SOFT_FILTER:bool=true;\n"}else{"override SOURCE_SUN_SOFT_FILTER:bool=false;\n"};
        let mut out=String::new();out.try_reserve_exact(source.len()+prefix.len())?;out.push_str(&source[..at]);out.push_str(prefix);out.push_str(&source[at..]);Ok(Cow::Owned(out))
    }
}
/// On GLES, the raw blocker-search global aliases the same genuine depth view
/// at a separate resource binding. Comparison/filter math remains unchanged.
pub(crate) fn adapt_for_device<'a>(source:Cow<'a,str>,soft:bool,device:&wgpu::Device)->Result<Cow<'a,str>>{
    let source=adapt(source,soft)?;
    if super::portable::needed(device){super::portable::adapt(source,device)}else{Ok(source)}
}
pub(crate) fn adapt<'a>(source: Cow<'a, str>, soft: bool) -> Result<Cow<'a, str>> {
    if !source.contains("fn source_sun_visibility(")
        || !source.contains("source_sun_depth:texture_depth_2d")
    {
        return declare(source,soft);
    }
    ensure!(
        source.len() <= MAX_SOURCE_BYTES,
        "Source Ultra shader cold byte envelope"
    );
    // Installed assembly may normalize line endings; authored files stay frozen.
    let source = if source.contains('\r') {
        Cow::Owned(source.replace("\r\n", "\n"))
    } else {
        source
    };
    let canonical = crate::sun_shadows::WGSL.replace("\r\n", "\n");
    ensure!(
        source.contains(&canonical),
        "Source directional helper differs from the authenticated receiver"
    );
    drop(canonical);
    let symbols = symbols(&source)?;
    let mut edits = Vec::new();
    edits.try_reserve_exact(2 * MAX_ENTRIES + 1)?;
    ensure!(
        edits.capacity() <= 2 * MAX_ENTRIES + 1,
        "Source shader edit allocation bound"
    );
    let mut t = Tokens::new(&source);
    let mut entries = 0;
    while let Some(token) = t.next() {
        if token.text != "@" || !t.take("fragment") {
            continue;
        }
        ensure!(entries < MAX_ENTRIES, "Source shader fragment-entry bound");
        while !t.take("fn") {
            t.next().context("Source fragment declaration")?;
        }
        let _name = t.next().context("Source fragment name")?;
        let open = t.next().context("Source fragment arguments")?;
        ensure!(open.text == "(", "Source fragment argument opening");
        let mut depth = 1;
        let mut previous = "";
        let mut pixel = None;
        let mut builtin = false;
        let close;
        loop {
            if depth == 1 && t.position() {
                builtin = true;
                continue;
            }
            let token = t.next().context("Source fragment argument closing")?;
            match token.text {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        close = token.start;
                        break;
                    }
                }
                ":" if depth == 1 => {
                    let ty = t.next().context("Source fragment argument type")?.text;
                    ensure!(
                        previous.len() <= 64,
                        "Source fragment argument identity bound"
                    );
                    if builtin {
                        pixel = Some(format!("{previous}.xy"));
                    } else if let Some((_, field)) =
                        symbols.iter().flatten().find(|(name, _)| *name == ty)
                    {
                        pixel = Some(format!("{previous}.{field}.xy"));
                    }
                    builtin = false;
                }
                _ => {}
            }
            previous = token.text;
        }
        let pixel = if let Some(pixel) = pixel {
            pixel
        } else {
            let comma = if source[open.end..close].trim().is_empty() {
                ""
            } else {
                ","
            };
            edits.push((
                close,
                format!("{comma}@builtin(position) source_shadow_position:vec4<f32>"),
            ));
            "source_shadow_position.xy".into()
        };
        let body = loop {
            let token = t.next().context("Source fragment body")?;
            if token.text == "{" {
                break token.end;
            }
        };
        edits.push((body, format!("source_shadow_pixel={pixel};")));
        entries += 1;
        ensure!(entries <= MAX_ENTRIES, "Source shader fragment-entry bound");
    }
    ensure!(
        entries > 0,
        "Source Ultra shader requires actual fragment entries"
    );
    let helper = source
        .find("fn source_sun_visibility(")
        .context("Source sun filter helper")?;
    let end = helper
        + source[helper..]
            .find("\n}")
            .context("Source sun filter end")?
        + 2;
    // Native receivers share the already bound sun control word, so switching
    // presets need not rebuild every colour and reflection pipeline. Keep
    // the authored specialization for legacy enabled (1) and WebGPU.
    let choice = if cfg!(target_arch = "wasm32") {
        "SOURCE_SUN_SOFT_FILTER"
    } else {
        "(source_sun_shadow.control.w > 2.5 || (source_sun_shadow.control.w == 1. && SOURCE_SUN_SOFT_FILTER))"
    };
    let filter=format!("{}\n{}\nfn source_sun_visibility(world:vec3<f32>,normal:vec3<f32>)->f32{{if({choice}){{return source_sun_visibility_soft(world,normal);}}return source_sun_visibility_high(world,normal);}}",source[helper..end].replacen("fn source_sun_visibility(","fn source_sun_visibility_high(",1),FILTER.replacen("fn source_sun_visibility(","fn source_sun_visibility_soft(",1));
    let filter_bytes=filter.len();
    edits.push((helper, filter));
    // The helper replacement precedes fragment entries in every assembled Source
    // shader. Copy once into exact funded capacity; no repeated String growth.
    edits.sort_unstable_by_key(|e| e.0);
    let extra: usize = edits.iter().map(|(_, s)| s.len()).sum();
    ensure!(
        extra <= 2 * MAX_ENTRIES * 256 + filter_bytes,
        "Source shader inserted bytes bound"
    );
    let size = source
        .len()
        .checked_add(extra)
        .context("Source shader output size")?;
    let mut result = String::new();
    result.try_reserve_exact(size)?;
    ensure!(
        result.capacity() <= size,
        "Source shader output allocation bound"
    );
    let mut copied = 0;
    for (at, insert) in edits {
        ensure!(at >= copied, "Source shadow declaration order");
        result.push_str(&source[copied..at]);
        result.push_str(&insert);
        copied = if at == helper { end } else { at };
    }
    result.push_str(&source[copied..]);
    declare(Cow::Owned(result),soft)
}
