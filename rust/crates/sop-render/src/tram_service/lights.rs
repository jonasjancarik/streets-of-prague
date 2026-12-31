//! Read-only actual current tram picture for Source lamps.ts. No new actor,
//! support, light resource or model placement is constructed here.
use super::*;
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct FittedLight {
    /// Genuine three.js world coordinates from the accepted front shell.
    pub lenses: [[f64; 3]; 2],
    pub heading: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct LightPicture {
    pub sequence: u64,
    pub kind: usize,
    pub fitted: Option<FittedLight>,
    /// Low seven switch bits on a driven 15T. Other cars follow the city clock.
    pub switches: Option<u8>,
}
impl Frame {
    fn light_picture(&self, source: &PreparedTrams, id: u64) -> Result<Option<LightPicture>> {
        let Some(front) = self.input.iter().find(|i| {
            i.id == id && i.part == 0 && matches!(i.surface, Surface::Body | Surface::Compact)
        }) else {
            return Ok(None);
        };
        let kind = source
            .metadata
            .kinds
            .get(front.kind)
            .context("tram light actual kind")?;
        if kind.sections.iter().enumerate().any(|(part, _)| {
            !self.input.iter().any(|i| {
                i.id == id
                    && i.kind == front.kind
                    && i.part == part
                    && matches!(i.surface, Surface::Body | Surface::Compact)
            })
        }) {
            return Ok(None);
        }
        let fitted = if front.surface == Surface::Body {
            kind.sections.first().and_then(|s| s.headlamp).map(|p| {
                let m = glam::DMat4::from_cols_array_2d(&front.model);
                FittedLight {
                    lenses: [1., -1.].map(|side| {
                        m.transform_point3(glam::dvec3(p[0], p[1], p[2] * side))
                            .to_array()
                    }),
                    // The accepted producer is Source Euler YZX; projecting its
                    // X axis recovers shell.rotation.y without losing its pitch.
                    heading: (-m.x_axis.z).atan2(m.x_axis.x),
                }
            })
        } else {
            None
        };
        ensure!(
            fitted.is_none_or(
                |f| f.heading.is_finite() && f.lenses.into_iter().flatten().all(f64::is_finite)
            ),
            "finite actual tram optic transform"
        );
        Ok(Some(LightPicture {
            sequence: self.status.sequence,
            kind: front.kind,
            fitted,
            switches: self.input.iter().find(|r|r.id==id && r.draw==cab::DESK)
                .map(|r|{
                    let on=(r.instruments[3]*1.35).fract()<0.52;
                    (r.instruments[6] as u32 & if on {127}else{15}) as u8
                }),
        }))
    }
}
impl Renderer {
    pub fn tram_light_picture(
        &self,
        source: &PreparedTrams,
        id: u64,
    ) -> Result<Option<LightPicture>> {
        self.trams_admission(source)?;
        self.tram_service
            .as_ref()
            .unwrap()
            .frame
            .light_picture(source, id)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "actual installed canonical tram model/anchor/current-picture CPU check"]
    fn actual_tram_anchor_current_picture_and_compact_fallback() -> Result<()> {
        let path = std::env::var("SOP_TRAM_LIGHT_CACHE")
            .context("set actual canonical tram cache path")?;
        let root = std::env::var_os("SOP_NATIVE_PUBLIC_ROOT").map(std::path::PathBuf::from).unwrap_or_else(||std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let cache = std::fs::read(path)?;
        ensure!(
            cache.len() <= sop_world::models::tram_service::MAX_CACHE_BYTES,
            "bounded actual bank"
        );
        let source = PreparedTrams::decode(
            &cache,
            &std::fs::read(root.join("trams.glb"))?,
            &std::fs::read(root.join("car-drivers.glb"))?,
        )?;
        assert_eq!((source.metadata.labels.len(),source.images.len(),MAX_INSTANCES),(37,184,442*32));
        let storage=quote(&source,crate::road_pose::Mode::Storage)?;
        let portable=quote(&source,crate::road_pose::Mode::UintTexture)?;
        // Compress the normals but keep the exact vertex count and all
        // geometry coordinates. Include the larger indexed cab reservation.
        // Count the decoded bank after installing the detailed T3.
        assert_eq!(source.vertices.len(),552_189);
        crate::tram_service::vertices::check(&source);
        // The 7:4 R8 atlas replaces the original six-level 1536 × 640
        // chain. Keep the existing retained family limit on both paths.
        assert_eq!(cab::mask::BYTES, 4_013_100);
        let desk = 2_159_640 - 1_726_796 + 4_013_100 - 1_310_400;
        assert_eq!(desk, cab::BYTES + cab::mask::BYTES as u64 - 4*552_189);
        // Clip position, flags, local eye and the projection tangents.
        let cameras = 2 * (80 + 320 + 80) + 8 * (16 + 4 + 16 + 8);
        let extra = desk + cameras + 184 * 336 * (2 * (4 * 8 + 8) + 4 * 4);
        assert_eq!((storage.resident_gpu,portable.resident_gpu),(66_130_540+extra,66_132_588+extra));
        assert_eq!((storage.recurring_gpu,portable.recurring_gpu),(1_357_824+cameras,1_357_824+cameras));
        assert_eq!((storage.upload_gpu,portable.upload_gpu),(64_772_716+desk,64_772_716+desk));
        assert!(storage.cpu_bytes>=size_of::<ReadyTrams>()+MAX_INSTANCES*(size_of::<Packed>()+size_of::<Instance>()));
        assert_eq!(storage.cpu_bytes,portable.cpu_bytes);
        let layout=pose_layout_entries(crate::road_pose::Mode::UintTexture);
        let camera=crate::camera_layout_entries();let atmosphere=crate::shared_atmosphere::layout_entries_portable();
        let limits=wgpu::Limits::downlevel_webgl2_defaults();
        crate::shadow_quality::portable::layout_limits(&limits,&[&camera,&layout,&[],&atmosphere])?;
        // Full current stays paid beside every candidate resident and upload.
        // These are actual Cache tokens/typed quotes, not renderer/device claims.
        let cache=sop_world::streaming::Cache::<()>::new(sop_world::streaming::Budget{cpu_bytes:2*portable.cpu_bytes,gpu_bytes:(storage.resident_gpu+storage.recurring_gpu+portable.resident_gpu+portable.recurring_gpu+portable.upload_gpu)as usize,..Default::default()})?;
        let old_cpu=cache.reserve_temporary_cpu(storage.cpu_bytes).unwrap();
        let old_gpu=cache.reserve_temporary_gpu((storage.resident_gpu+storage.recurring_gpu)as usize).unwrap();
        let candidate_cpu=cache.reserve_temporary_cpu(portable.cpu_bytes).unwrap();
        let mut candidate_gpu=cache.reserve_temporary_gpu((portable.resident_gpu+portable.recurring_gpu+portable.upload_gpu)as usize).unwrap();
        assert!(cache.reserve_temporary_cpu(1).is_none()&&cache.reserve_temporary_gpu(1).is_none());
        let upload=candidate_gpu.split_owned(portable.upload_gpu as usize)?;
        assert_eq!(cache.counts().external_gpu_bytes,cache.gpu_capacity());
        drop(upload); // Only the simulated ACK portion; no device claim.
        drop((candidate_cpu,candidate_gpu));
        assert_eq!(cache.counts().cpu_bytes,old_cpu.bytes());assert_eq!(cache.counts().external_gpu_bytes,old_gpu.bytes());
        drop((old_cpu,old_gpu));assert_eq!((cache.counts().cpu_bytes,cache.counts().external_gpu_bytes),(0,0));
        eprintln!("actual37routes/184layers/14144rows: storage={storage:?},portable={portable:?}; same96B and complete old/current+candidate+Queue invoice");
        let mut frame = Frame::new();
        assert_eq!(cab::collector_parts(&source).map(|p|p.len()),[108,72,36]);
        let fitted = cab::replaced_parts(&source);
        assert_eq!(fitted.each_ref().map(|r| r.len()), [936,300,192,240,420], "street desk, plinth, blade, mirrors and driver chair");
        assert!(fitted.into_iter().flatten().all(|j|source.vertices[j].uv==[0.;2]));
        for (kind, k) in source.metadata.kinds.iter().enumerate() {
            let matrix = glam::DMat4::from_translation(glam::dvec3(3., 5., -7.))
                * glam::DMat4::from_rotation_y(0.7)
                * glam::DMat4::from_rotation_z(0.04);
            let mut rows: Vec<_> = k
                .sections
                .iter()
                .enumerate()
                .map(|(part, s)| Instance {
                    id: 7,
                    route: 0,
                    kind,
                    part,
                    draw: s.body,
                    surface: Surface::Body,
                    model: matrix.to_cols_array_2d(),
                    opening: 0.428,
                    aft_opening: 0.573,
                    instruments: [0.;8],
                    cab_indications: 0,
                    destination: 0,
                })
                .collect();
            // Interleaved actors, nonconsecutive IDs, multiple surfaces. Compare
            // packed order against independent per-draw scans on real sections.
            let mut mixed = Vec::new();
            for id in [u64::from(u32::MAX), 0, 7] {
                for &row in rows.iter().rev() {
                    let s = &k.sections[row.part];
                    let mut add = |draw, surface| mixed.push(Instance { id, draw, surface, ..row });
                    add(s.glass, Surface::Glass);
                    if let Some(draw) = s.numbers { add(draw, Surface::Fleet); }
                    add(row.draw, Surface::Body);
                }
            }
            assert!(frame.prepare(&source, &mixed)?);
            assert!(!frame.prepare(&source, &mixed)?);
            assert_eq!(frame.status.actors, 3);
            let mut first = 0;
            for (draw, range) in frame.ranges.iter().enumerate() {
                let mut end = first;
                for i in mixed.iter().filter(|i| i.draw == draw) {
                    let p = frame.rows[end];
                    assert_eq!(p.model, i.model.map(|c| c.map(|v| v as f32)));
                    assert_eq!(frame.surfaces[draw], i.surface);
                    assert_eq!(p.surface & 7, i.surface as u32);
                    assert_eq!(p.surface >> 3, i.cab_indications);
                    assert_eq!(f32::from_bits(p.control), i.opening);
                    assert_eq!(f32::from_bits(p.aft), i.aft_opening);
                    let number = k.sections[i.part].fleet_series.map_or(0, |[first, last]| first + i.id % (last - first + 1));
                    assert_eq!(p.text[0], number as f32);
                    end += 1;
                }
                assert_eq!(*range, first as u32..end as u32);
                first = end;
            }
            assert_eq!(first, mixed.len());
            if kind == 0 {
                let capacities = (frame.keys.capacity(), frame.rows.capacity(), frame.input.capacity());
                let full: Vec<_> = (0..MAX_INSTANCES).rev()
                    .map(|n| Instance { id: n as u64, ..mixed[n % mixed.len()] }).collect();
                assert!(frame.prepare(&source, &full)?);
                assert_eq!(frame.status.actors, MAX_INSTANCES);
                assert_eq!(frame.rows.len(), MAX_INSTANCES);
                assert_eq!(capacities, (frame.keys.capacity(), frame.rows.capacity(), frame.input.capacity()));
                assert!(frame.prepare(&source, &mixed)?);
            }
            let seq = frame.status.sequence;
            let old = bytemuck::cast_slice::<_,u8>(&frame.rows).to_vec();
            mixed.push(mixed[0]);
            assert!(frame.prepare(&source, &mixed).is_err());
            assert_eq!(frame.status.sequence, seq);
            assert_eq!(bytemuck::cast_slice::<_,u8>(&frame.rows), old);
            assert!(!frame.prepare(&source, &mixed[..mixed.len()-1])?);
            frame.prepare(&source, &rows)?;
            let light = frame
                .light_picture(&source, 7)?
                .context("actual full current tram picture")?;
            assert!(frame.light_picture(&source, 8)?.is_none());
            let anchor = k.sections[0]
                .headlamp
                .context("actual front optical metadata")?;
            let fitted = light.fitted.context("actual fitted optics")?;
            assert!((fitted.heading - 0.7).abs() < 1e-12);
            for (i, side) in [1., -1.].into_iter().enumerate() {
                assert_eq!(
                    fitted.lenses[i],
                    matrix
                        .transform_point3(glam::dvec3(anchor[0], anchor[1], side * anchor[2]))
                        .to_array()
                );
            }
            if rows.len() > 1 {
                frame.prepare(&source, &rows[..1])?;
                assert!(
                    frame.light_picture(&source, 7)?.is_none(),
                    "incomplete actor must not authorize lamps"
                );
            }
            if kind==0 {
                use crate::tram_service::cab;
                let mut desk=Instance{draw:cab::DESK,surface:Surface::Cab,..rows[0]};
                desk.instruments[0]=cab::motion(10.,0.75,5./7.);
                desk.instruments[6]=0x8db000u32 as f32;
                desk.instruments[7]=0xabcdefu32 as f32;
                let mut lever=Instance{draw:cab::LEVER,..desk};
                lever.instruments[7]=0xfeffu32 as f32;
                let mut blade=Instance{draw:cab::WIPER,..desk};
                // Upper seat stop and mid-swing arm. The same row carries
                // a full-precision crank, the collector and the terminal.
                blade.instruments[6]=(511u32 | (80<<17)) as f32;
                blade.aft_opening=128./255.;
                frame.prepare(&source,&[lever,desk,blade])?;
                let hud=frame.rows[frame.ranges[cab::DESK].start as usize];
                assert_eq!(frame.ranges[super::CAB_PANE],frame.ranges[cab::DESK]);
                assert_eq!(frame.surfaces[super::CAB_PANE],Surface::Glass);
                assert_eq!(hud.control,0xff8db000);
                assert_eq!(hud.aft,0xfeabcdef);
                let arm=frame.rows[frame.ranges[cab::WIPER].start as usize];
                assert_eq!(f32::from_bits(arm.control),blade.opening);
                assert_eq!(arm.aft,0x80abcdef);
                assert_eq!(arm.caption>>24,0xdb);
                let [first,last]=k.sections[0].fleet_series.unwrap();
                assert!(arm.text[0]<0.);
                assert_eq!((-arm.text[0]) as u64 & 16383,first+desk.id%(last-first+1));
                assert_eq!(((-arm.text[0]) as u32 >> 14)&127,80);
                assert_eq!((-arm.text[0]) as u32 >> 21,5);
                crate::tram_service::saloon::check_bases(&source);
                // No phantom boardings from a partial car. Store exactly one
                // extra range on the full articulated picture, with no realloc.
                assert_eq!(frame.status.saloon_figures,0);
                let mut train=rows.clone();
                train.extend([desk,blade,lever]);
                for load in [56u32,200,112,0] {
                    train.last_mut().unwrap().cab_indications=load<<21;
                    assert!(frame.prepare(&source,&train)?);
                    assert_eq!(frame.status.saloon_figures,load as usize);
                    let bays=crate::tram_service::saloon::BAYS;
                    assert_eq!(frame.rows.len(),train.len()+load as usize+bays);
                    assert_eq!(frame.ranges[super::BAYS].len(),bays);
                    assert_eq!(frame.ranges[super::SALOON].len(),load as usize);
                    assert_eq!(frame.rows.capacity(),crate::tram_service::MAX_INSTANCES);
                    assert_eq!(frame.status.actors,1);
                }
            }
            for r in &mut rows {
                r.surface = Surface::Compact;
                r.draw = k.sections[r.part].compact;
            }
            frame.prepare(&source, &rows)?;
            assert!(frame.light_picture(&source, 7)?.unwrap().fitted.is_none());
            frame.prepare(&source, &[])?;
            assert!(frame.light_picture(&source, 7)?.is_none());
            eprintln!(
                "actual {:?} sections={} fittedAnchor={anchor:?}",
                k.name,
                k.sections.len()
            );
        }
        Ok(())
    }
}
