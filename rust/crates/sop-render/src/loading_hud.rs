//! A cold loading page borrows the actual prepared HUD between two GPU
//! preparation stages. No second atlas, pipeline, buffer or scene.
use super::{Hud, HudPlacement, Renderer};

pub struct LoadingHud {
    hud: Hud,
    owner: std::sync::Arc<()>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    poster: Option<Box<crate::start_poster::Bank>>,
}

impl Renderer {
    // Setup only compiles pipelines. The loading page continues drawing
    // with this renderer's kit until the worker reclaims it for play.
    pub(crate) fn has_scene_hud(&self) -> bool {
        self.hud.is_some() || self.loading_hud_owner.strong_count() != 0
    }
    pub fn take_loading_hud(&mut self) -> Option<LoadingHud> {
        let hud = self.hud.take()?;
        let owner = std::sync::Arc::new(());
        self.loading_hud_owner = std::sync::Arc::downgrade(&owner);
        Some(LoadingHud {
            hud,
            owner,
            poster: self.start_poster.take(),
            device: self.device.clone(),
            queue: self.queue.clone(),
        })
    }
    pub fn return_loading_hud(&mut self, mut page: LoadingHud) {
        assert!(self.hud.is_none() && self.start_poster.is_none() && self.device == page.device);
        assert!(self.loading_hud_owner.ptr_eq(&std::sync::Arc::downgrade(&page.owner)));
        self.loading_hud_owner = std::sync::Weak::new();
        self.start_poster = page.poster.take();
        page.hud.state.invalidate();
        page.hud.count = 0;
        self.hud = Some(page.hud);
    }
}

fn placement(lines: &[String], w: u32, h: u32) -> Option<HudPlacement> {
    let columns = lines.iter().map(|s| s.chars().count()).max()? as f32;
    let (width, height) = (columns * 6. + 4., lines.len() as f32 * 10. + 3.);
    let scale = ((w as f32 - 24.) / width)
        .min((h as f32 - 24.) / height)
        .floor()
        .min(4.);
    (scale >= 2.).then_some(HudPlacement {
        origin: [
            (w as f32 - width * scale) * 0.5,
            (h as f32 - height * scale) * 0.5,
        ],
        scale,
    })
}
impl LoadingHud {
    pub fn present(
        &mut self,
        frame: wgpu::SurfaceTexture,
        lines: &[String],
        picture: Option<crate::start_poster::Picture>,
        cs: bool,
        share: f32,
    ) -> bool {
        let (w, h) = (frame.texture.width(), frame.texture.height());
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let poster = picture.and_then(|picture| {
            self.poster
                .as_mut()
                .filter(|_| picture.extent == [w, h])
                .and_then(|b| b.loading_picture(picture).then_some(b))
        });
        self.hud.state.invalidate();
        let text = if let Some(bank)=poster.as_ref() {
            self.hud.state.update_start(lines, w, h, cs,bank.title()).is_ok()
        } else {
            let layout = placement(lines, w, h);
            layout.is_some() && self.hud.state.update_at(lines, w, h, layout).is_ok()
        };
        if text { self.hud.state.loading_bar(share); }
        let drawn;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source loading status"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.008,
                            g: 0.013,
                            b: 0.020,
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            drawn = poster.as_ref().and_then(|b| {
                b.draw(
                    &mut pass,
                    frame.texture.format(),
                    crate::portraits::Output::Hud,
                )
            });
            if text {
                let v = self.hud.state.vertices();
                self.queue
                    .write_buffer(&self.hud.vertices, 0, bytemuck::cast_slice(v));
                pass.set_pipeline(&self.hud.pipeline);
                pass.set_bind_group(0,&self.hud.fonts,&[]);
                pass.set_vertex_buffer(0, self.hud.vertices.slice(..));
                pass.draw(0..v.len() as u32, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        let illustrated = drawn.is_some();
        if let (Some(b), Some(drawn)) = (poster, drawn) {
            b.submitted(drawn);
        }
        self.queue.present(frame);
        illustrated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stage_percentage_and_track_share_the_same_reserved_hud() {
        let mut state = crate::hud::State::new();
        let base = state.vertices().as_ptr();
        for (w,h) in [(480,320),(960,640),(3840,2160)] {
            let lines = ["STREETS OF PRAGUE".into(),String::new(),
                "PŘÍPRAVA ULICE...".into(),String::new(),"NAČÍTÁNÍ 35 %   4/6".into()];
            for artwork in [false,true] {
                state.invalidate();
                if artwork {
                    state.update_start(&lines,w,h,true,[1.;2]).unwrap();
                } else {
                    state.update_at(&lines,w,h,placement(&lines,w,h)).unwrap();
                }
                let n=state.vertices().len();
                state.loading_bar(0.359);
                let bar=&state.vertices()[n..];
                assert_eq!(bar.len(),18);
                let length=|i:usize| bar[i+2].position[0]-bar[i].position[0];
                assert!((length(12)/length(6)-0.359).abs()<0.00001);
                assert!(bar.iter().all(|v|v.position[..2].iter().all(|x|x.abs()<1.)));
                assert_eq!(base,state.vertices().as_ptr());
            }
        }
    }
    #[test]
    fn cold_panel_fits_czech_and_english_without_reallocating_the_game_hud() {
        let mut state = crate::hud::State::new();
        let base = state.vertices().as_ptr();
        for line in [
            "LOADING PEOPLE AND VEHICLES...",
            "NAČÍTÁNÍ LIDÍ A VOZIDEL...",
        ] {
            let lines = [
                "STREETS OF PRAGUE".into(),
                line.into(),
                "ZBÝVÁ ASI 20 SEKUND".into(),
            ];
            for (w, h) in [(480, 320), (960, 640), (3840, 2160)] {
                let p = placement(&lines, w, h).unwrap();
                state.update_at(&lines, w, h, Some(p)).unwrap();
                assert!(!state.vertices().is_empty());
                assert!(
                    state
                        .vertices()
                        .iter()
                        .all(|v| v.position[..2].iter().all(|x| x.abs() < 1.))
                );
                assert_eq!(base, state.vertices().as_ptr());
            }
            assert!(placement(&lines, 80, 40).is_none());
        }
    }
}
