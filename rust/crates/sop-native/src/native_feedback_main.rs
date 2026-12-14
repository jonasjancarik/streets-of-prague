use crate::*;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
impl App {
    pub(super) fn export_native_feedback(&mut self, scripted: Option<&str>) -> Result<()> {
        anyhow::ensure!(
            self.controls_help.services_open(),
            "open web services first"
        );
        anyhow::ensure!(self.presentation_frame_ready, "Native picture is preparing");
        self.clear_play_input();
        let path = if let Some(path) = scripted {
            anyhow::ensure!(
                self.options.scripted,
                "explicit feedback path requires scripted mode"
            );
            Some(native_photo_main::scripted_export_path(
                Path::new(path),
                "json",
            )?)
        } else {
            let handle = self
                .window
                .as_ref()
                .context("feedback window unavailable")?
                .window_handle()?;
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                anyhow::bail!("feedback Save As unavailable");
            };
            match unsafe {
                native_save_dialog::save_feedback_as(
                    handle.hwnd.get() as *mut _,
                    self.pause_menu.status().language,
                )
            }
            .map_err(|e| anyhow::anyhow!("feedback Save As: {e:?}"))?
            {
                native_save_dialog::Selection::Cancelled => None,
                native_save_dialog::Selection::File(path) => Some(path),
            }
        };
        let Some(path) = path else {
            self.controls_help
                .report_feedback("EXPORT CANCELLED", "EXPORT ZRUŠEN");
            return Ok(());
        };
        anyhow::ensure!(
            path.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                && !path.exists(),
            "choose a new feedback JSON file"
        );
        let stream = self
            .streaming
            .as_ref()
            .context("feedback actual World unavailable")?;
        let gpu = self
            .gpu
            .as_ref()
            .context("feedback actual GPU unavailable")?;
        let target = gpu
            .source_target
            .as_ref()
            .context("feedback actual Source target unavailable")?;
        let (w, h) = (gpu.config.width, gpu.config.height);
        let pixels = u64::from(w) * u64::from(h);
        anyhow::ensure!(
            pixels > 0
                && pixels <= native_feedback::MAX_PIXELS as u64
                && target.extent().width() == w
                && target.extent().height() == h,
            "feedback current bounded framebuffer"
        );
        // The actual accepted same-extent target defines the duplicate capture kit.
        // Existing mapped readback and RGBA data, reduced pixels, PNG/compressor,
        // base64/JSON and dialog/context envelopes all coexist under this loan.
        let cpu_bytes = usize::try_from(pixels * 8)?
            + 4 * (native_feedback::MAX_EDGE as usize).pow(2)
            + 4 * native_feedback::MAX_PNG
            + 2 * native_feedback::MAX_CAPSULE
            + 4 * 1024 * 1024;
        let stride = (u64::from(w) * 4).div_ceil(256) * 256;
        let gpu_bytes = usize::try_from(
            target.texture_bytes()
                + target.post_texture_bytes()
                + target.mirror_texture_bytes()
                + pixels * 4
                + stride * u64::from(h)
                + 1024 * 1024,
        )?;
        let cpu = stream
            .cache
            .reserve_temporary_cpu(cpu_bytes)
            .context("feedback capture CPU is busy; try again")?;
        let gpu_credit = stream
            .cache
            .reserve_temporary_gpu(gpu_bytes)
            .context("feedback capture GPU is busy; try again")?;
        let camera = self.camera.context("feedback current camera unavailable")?;
        let context = format!(
            "Streets of Prague Native {}\nPhysical handling; scene {}\nMap {} / {}\nGraphics {:?}\nFramebuffer {}x{}; HUD and minimap omitted\nNative diagnostic, not a browser replay. No saved game or local paths attached.",
            env!("CARGO_PKG_VERSION"),
            self.scene_epoch,
            stream.index().area,
            stream.index().built,
            gpu.renderer.adapter.get_info().name,
            w,
            h
        );
        let conditions = self.progress.weather.conditions();
        let scenario = format!(
            "Native scene diagnostic (not a browser replay):\n{}",
            serde_json::to_string(
                &serde_json::json!({"map":stream.index().area,"elapsed":self.game.elapsed,"driving":self.game.driving,"player_air":self.player_air.current().map(|(_,air)|air.point),"boat_active":self.boats.active(),"walker":[self.game.walker.x,self.game.walker.y],"car":{"type":self.game.car.body_key(),"at":[self.game.car.x,self.game.car.y,self.game.car.h],"velocity":[self.game.car.vx,self.game.car.vy]},"clock_seconds":self.progress.clock.t,"weather":{"wet":conditions.wet,"rain":conditions.rain,"snow":conditions.cover},"view":format!("{:?}",self.game.view),"camera":{"eye":camera.eye,"target":camera.target,"up":camera.up,"fov":camera.fov}})
            )?
        );
        let mut png = Vec::new();
        if let Err(error) = self.capture_frame_sink(Path::new(""), true, Some(&mut png),false) {
            // A timed-out readback may still retain the duplicate GPU kit.
            // Stop that actual device before its paid region can be refunded.
            if let Some((_, mut gpu)) = native_gpu_retirement::take(&mut self.gpu, &mut self.generation)
                .map_err(anyhow::Error::msg)?
            {
                gpu.destroy_device();
                self.retire_car_picture(gpu);
            }
            return Err(error.context("Native feedback clean capture"));
        }
        // Capture waits for the real GPU readback; its textures/buffer have dropped.
        drop(gpu_credit);
        let capsule = native_feedback::capsule(&context, &scenario, &png)?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        use std::io::Write;
        file.write_all(&capsule)?;
        file.flush()?;
        self.feedback.exported = true;
        self.feedback.bytes = capsule.len();
        self.feedback.width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        self.feedback.height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        drop(capsule);
        drop(png);
        drop(cpu);
        self.controls_help.report_feedback(
            "REPORT SAVED - B REVIEW IN BROWSER",
            "ZPRÁVA ULOŽENA - B OTEVŘÍT V PROHLÍŽEČI",
        );
        Ok(())
    }
}
