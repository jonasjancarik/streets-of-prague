use super::nr_share::{Handles, Mailbox, adapter_uuid};
use anyhow::{Context, Result, ensure};
use dlss_wgpu::neural_rendering as nr;
use std::{
    ffi::OsString,
    io::{self, BufRead, Write},
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::Path,
};
use wgpu::*;

// Pin the exact local, explicitly prepared binaries. A changed NVIDIA driver
// requires preparing a new worker. A digest is not a publisher signature.
fn verified_file(path: &Path, expected: &str) -> Result<std::fs::File> {
    use sha2::{Digest, Sha256};
    use std::os::windows::fs::OpenOptionsExt;
    let mut file = std::fs::File::options()
        .read(true)
        .share_mode(1)
        .open(path)?;
    let mut digest = Sha256::new();
    io::copy(&mut file, &mut digest)?;
    ensure!(
        format!("{:X}", digest.finalize()) == expected.trim(),
        "NR runtime file changed: {}",
        path.display()
    );
    Ok(file)
}

fn parse_handles(hello: &str) -> Result<Handles> {
    let mut fields = hello.split_whitespace();
    ensure!(
        fields.next() == Some("SOPNR2"),
        "incompatible NR worker protocol"
    );
    let uuid = u128::from_str_radix(fields.next().context("missing adapter")?, 16)?.to_le_bytes();
    let mut indices = [0; 4];
    for index in &mut indices {
        *index = fields.next().context("missing memory index")?.parse()?;
    }
    let mut values = [0usize; 6];
    for i in 0..values.len() {
        let x = fields.next().context("missing handle")?.parse()?;
        ensure!(
            x != 0 && x != usize::MAX && !values[..i].contains(&x),
            "invalid or duplicated NT handle"
        );
        values[i] = x;
    }
    ensure!(fields.next().is_none());
    // The parent duplicates the NT handles into this process before sending them.
    let objects = values.map(|value| unsafe { OwnedHandle::from_raw_handle(value as _) });
    Ok(Handles {
        uuid,
        indices,
        objects,
    })
}

pub fn run(args: &[OsString]) -> Result<()> {
    ensure!(args.len() == 6, "--live DRIVER CACHE WIDTH HEIGHT");
    let w = args[4].to_str().context("width")?.parse::<u32>()?;
    let h = args[5].to_str().context("height")?.parse::<u32>()?;
    ensure!(
        Mailbox::supports_size([w, h]),
        "unsupported NR extent {w}x{h}"
    );
    let mut lines = io::stdin().lock().lines();
    let handles = parse_handles(&lines.next().context("missing mailbox")??)?;
    let exe = std::env::current_exe()?;
    let base = exe.parent().context("missing NR runtime directory")?;
    let _model = verified_file(
        &base.join("nvngx_dlssnr.dll"),
        "DCC0DC2414AEDEC4A8E084647070383BE068554042587180C20C784D4772D36F",
    )?;
    let _driver = verified_file(
        Path::new(&args[2]),
        &std::fs::read_to_string(base.join("driver.sha256"))?,
    )?;
    let mut desc = InstanceDescriptor::new_without_display_handle();
    desc.backends = Backends::VULKAN;
    let instance = Instance::new(desc);
    let adapter = pollster::block_on(instance.enumerate_adapters(Backends::VULKAN))
        .into_iter()
        .find(|a| adapter_uuid(a).ok() == Some(handles.uuid) && a.get_info().vendor == 0x10de)
        .context("matching NVIDIA Vulkan adapter unavailable")?;
    let (device, queue) =
        unsafe { nr::probe_device(&adapter, Path::new(&args[2]), Path::new(&args[3]), w, h)? };
    let mailbox = Mailbox::new(&device, [w, h], Some(handles))?;
    let mut timer = super::timing::Timer::new(&device);
    let mut out = io::stdout().lock();
    writeln!(out, "ready SOPNR2")?;
    out.flush()?;
    let result = (|| -> Result<()> {
        for line in lines {
            let line = line?;
            ensure!(line == "frame" || line == "reset", "unknown NR request");
            mailbox.evaluate(&queue, |cmd, images| unsafe {
                let slot = timer.as_mut().and_then(|t| t.begin(cmd));
                nr::record_live(cmd, images, [w, h], line == "reset")?;
                if let (Some(t), Some(base)) = (&mut timer, slot) {
                    t.end(cmd, base);
                }
                Ok(())
            })?;
            if let Some(t) = &timer {
                t.submitted(&queue);
            }
            writeln!(out, "queued")?;
            out.flush()?;
        }
        Ok(())
    })();
    device.poll(PollType::wait_indefinitely())?;
    unsafe {
        nr::close()?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_incomplete_duplicate_or_wrong_protocol_before_import() {
        for header in [
            "SOPNR1 00 1 1 2 2 4 5 6 7 8 9",
            "SOPNR2 00 1 1 2 2 4 5 6 7 8",
            "SOPNR2 00 1 1 2 2 4 5 6 7 8 4",
            "SOPNR2 00 1 1 2 2 0 5 6 7 8 9",
            "SOPNR2 00 1 1 2 2 4 5 6 7 8 9 extra",
        ] {
            assert!(parse_handles(header).is_err());
        }
    }
    #[test]
    fn accepts_six_transferred_owned_handles_and_same_uuid() {
        use std::{fmt::Write as _, os::windows::io::IntoRawHandle};
        let uuid = [0xf1, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let mut header = format!("SOPNR2 {:032x} 1 2 3 4", u128::from_le_bytes(uuid));
        for _ in 0..6 {
            let f = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
            write!(header, " {}", f.into_raw_handle() as usize).unwrap();
        }
        let handles = parse_handles(&header).unwrap();
        assert_eq!(handles.uuid, uuid);
        assert_eq!(handles.indices, [1, 2, 3, 4]);
    }
    #[test]
    fn changed_binary_is_rejected_before_loading() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(verified_file(&path, &"0".repeat(64)).is_err());
    }
}
