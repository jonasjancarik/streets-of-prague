//! Synchronous bridge to the pinned codec after its actual ready Promise.
//! Rust retains GLB/Plan validation and aligned output ownership. Copies avoid
//! aliasing the Rust linear heap while another Wasm instance decodes a stream.
use anyhow::{Context, Result, ensure};
use std::cell::RefCell;
use wasm_bindgen::JsValue;
pub const CODEC_RETAINED_BYTES: usize = 2 * 1024 * 1024;
pub const CODEC_CALL_BYTES: usize = 1024 * 1024;
thread_local! {static CODEC:RefCell<Option<js_sys::Function>>=const{RefCell::new(None)};}
pub fn install(decoder: js_sys::Function) -> Result<()> {
    CODEC.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(current) = slot.as_ref() {
            ensure!(
                current == &decoder,
                "Source meshopt codec owner replacement"
            );
        } else {
            *slot = Some(decoder);
        }
        Ok(())
    })
}
pub(super) fn decode(
    destination: &mut [u8],
    source: &[u8],
    count: usize,
    stride: usize,
    attributes: bool,
    filter: &str,
) -> Result<()> {
    let bound = count
        .checked_add(3)
        .and_then(|n| (n & !3).checked_mul(stride)?.checked_add(source.len()))
        .context("Source codec call overflow")?;
    ensure!(
        bound <= CODEC_CALL_BYTES,
        "Source meshopt bridge call exceeds prepaid codec child"
    );
    ensure!(
        count.checked_mul(stride) == Some(destination.len()),
        "Source codec target width"
    );
    CODEC.with(|slot| {
        let slot = slot.borrow();
        let decoder = slot.as_ref().context("Source meshopt decoder not ready")?;
        let target = js_sys::Uint8Array::new_with_length(u32::try_from(destination.len())?);
        let source = js_sys::Uint8Array::from(source);
        decoder
            .call6(
                &JsValue::NULL,
                &target,
                &JsValue::from_f64(count as f64),
                &JsValue::from_f64(stride as f64),
                &source,
                &JsValue::from_str(if attributes {
                    "ATTRIBUTES"
                } else {
                    "TRIANGLES"
                }),
                &JsValue::from_str(filter),
            )
            .map_err(|error| anyhow::anyhow!("Source meshopt decode: {error:?}"))?;
        target.copy_to(destination);
        Ok(())
    })
}
