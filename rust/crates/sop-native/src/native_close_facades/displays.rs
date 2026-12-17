use super::State;
impl State {
    pub(crate) fn shop_displays(
        &self,
        stream: &crate::streaming::Streaming,
        open: bool,
        out: &mut Vec<sop_render::umbrellas::terraces::Stall>,
    ) {
        use sop_core::play::Ground;
        for row in self
            .rows
            .iter()
            .filter(|r| r.visible && r.current(&stream.cache))
        {
            let Some(tile) = stream
                .cache
                .resident(row.key.ticket.tile)
                .and_then(|r| r.payload.as_ref())
            else {
                continue;
            };
            let Some(c) = tile.close.iter().find(|c| c.primary.key == row.key) else {
                continue;
            };
            for m in &c.primary.shop_mounts {
                let pose = m.pose.get_or_init(|| {
                    let [x, h, z] = m.wall;
                    let [nx, nz] = m.normal;
                    let mut heights = [0.; 3];
                    for (i, side) in [-0.46, 0., 0.46].into_iter().enumerate() {
                        for distance in [0.34, 0.57, 1.32, 2.07] {
                            let px = x + nz * side + nx * distance;
                            let py = -(z - nx * side + nz * distance);
                            let ticket = stream.coverage.at([px, py])?;
                            let world = &stream.cache.resident(ticket)?.payload.as_ref()?.world;
                            if stream.placement_cell(px, py)? != 0 || stream.road_at(px, py)? {
                                return None;
                            }
                            let t = &world.tiles.first()?.metadata;
                            let paved = [
                                (&t.roads, "pavement"),
                                (&t.roads, "pavement_asphalt"),
                                (&t.roads, "path"),
                                (&t.areas, "square"),
                                (&t.areas, "square_setts"),
                                (&t.areas, "square_asphalt"),
                                (&t.areas, "cover_paving"),
                            ]
                            .iter()
                            .any(|(map, key)| {
                                map.get(*key).is_some_and(|polys| {
                                    polys
                                        .iter()
                                        .any(|poly| sop_world::bounded::in_polygon(poly, px, py))
                                })
                            });
                            if !paved {
                                return None;
                            }
                        }
                        heights[i] =
                            stream.ground(x + nx * 0.34 + nz * side, -z - nz * 0.34 + nx * side);
                    }
                    if !heights.iter().all(|v| v.is_finite())
                        || heights.into_iter().fold(f64::NEG_INFINITY, f64::max)
                            - heights.into_iter().fold(f64::INFINITY, f64::min)
                            > 0.12
                        || (heights[1] - h).abs() > 0.35
                    {
                        return None;
                    }
                    Some(
                        [
                            x + nx * 0.34,
                            -z - nz * 0.34,
                            heights[1] + 0.018,
                            nx.atan2(nz),
                        ]
                        .map(|v| v as f32),
                    )
                });
                if open && let Some(pose) = *pose {
                    out.push(sop_render::umbrellas::terraces::Stall {
                        pose,
                        kind: m.model,
                    });
                }
            }
        }
    }
}
