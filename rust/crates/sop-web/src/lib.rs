//! Browser fetch adapter and executable shared Rust walking/driving host.
#[cfg(target_arch = "wasm32")]
mod audio;
mod roof;
mod weather;
#[cfg(target_arch="wasm32")]
mod post;
#[cfg(target_arch = "wasm32")]
mod foreground_audio;
#[cfg(target_arch = "wasm32")]
mod world_audio;
#[cfg(target_arch = "wasm32")]
mod traffic_audio;
#[cfg(target_arch = "wasm32")]
mod radio;
// The same Source car.radio save codec as native (read on load, patched only
// with an actual OwnerStation write on save).
#[cfg(target_arch = "wasm32")]
#[path = "../../sop-native/src/saves/radio.rs"]
mod native_saves_radio;
#[cfg(target_arch = "wasm32")]
mod gpu;
#[cfg(target_arch="wasm32")]
mod resolution;
#[cfg(target_arch="wasm32")]
mod textures;
#[cfg(target_arch="wasm32")]
mod detailed;
#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
mod session;
#[cfg(target_arch = "wasm32")]
mod source;
#[cfg(target_arch="wasm32")]
mod rapier;
#[cfg(target_arch="wasm32")]
mod van;
#[cfg(target_arch="wasm32")]
mod traffic;
#[cfg(target_arch="wasm32")]
#[allow(dead_code,reason="Connected Police owner admission is staged behind the whole family resource transaction")]
mod police;
// Existing host-neutral owners, not additional service instances. Their
// constructors remain gated by the real paid model/Scene/city adapters.
#[cfg(target_arch="wasm32")]
mod navigation{pub(crate) use crate::traffic::roads::{KnownRoads,Roads as Navigation};}
// Source directions: the shared Native Satnav, route query, walking query,
// lane assist, route values and map street picture over the same City roads.
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_mission_route.rs"]
#[allow(dead_code,reason="Shared directions query keeps its Native serialization carriers")]
mod native_mission_route;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_mission_walk.rs"]
#[allow(dead_code,reason="Shared walking query keeps its Native boat-approach adapter")]
mod native_mission_walk;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_satnav.rs"]
#[allow(dead_code,reason="Shared Satnav owner keeps Native diagnostic accessors")]
mod native_satnav;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_navigation_line.rs"]
mod native_navigation_line;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_minimap.rs"]
#[allow(dead_code,reason="Shared street picture keeps its Native minimap frame accessors")]
mod native_minimap;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_lane_assist.rs"]
#[allow(dead_code,reason="Shared Shift assist keeps its target-free Native wrapper")]
mod native_lane_assist;
#[cfg(target_arch="wasm32")]
mod directions;
// Find a place (F) on the open map: the shared Native/Source dev.ts lookup
// rules (names catalogue, folding, ranking, coordinates and map links).
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_map_search/data.rs"]
mod native_map_search_data;
#[cfg(target_arch="wasm32")]
mod place_search;
#[cfg(target_arch="wasm32")]
mod assets{pub(crate) use crate::browser::FetchAssets as Assets;}
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_police.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_police;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_police_routes.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_police_routes;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_police_assets.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_police_assets;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_onfoot_arrival.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_onfoot_arrival;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_medical.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_medical;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_medical_assets.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_medical_assets;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_medical_people.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_medical_people;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_medical_pose.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_medical_pose;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_fire.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_fire;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_fire_assets.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_fire_assets;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_fire_people.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_fire_people;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_fire_pose.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_fire_pose;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_fires.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_fires;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_service_packets.rs"]
#[allow(dead_code,reason="Canonical shared responder API retains Native compatibility methods beside the browser host")]
mod native_service_packets;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_police_view.rs"]
#[allow(dead_code,reason="Canonical Police view retains Native wrappers beside the browser full-Source host")]
mod native_police_view;
#[path="../../sop-native/src/native_signal_placement.rs"]
#[allow(dead_code,reason="Canonical pure placement owner retains Native presentation and parking accessors")]
mod native_signal_placement;
// Compatibility paths for the unchanged shared Source CPU owners. These
// names do not add another state, allocator, body or movement implementation.
#[cfg(target_arch="wasm32")]
mod native_motion{pub(crate) use sop_app::road_motion::*;}
#[cfg(target_arch="wasm32")]
mod native_player_vehicle{pub(crate) use sop_app::road_player::*;}
#[cfg(target_arch="wasm32")]
mod native_physics{pub(crate) use sop_physics::*;}
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_rigid_person_effects.rs"]
mod native_rigid_person_effects;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_traffic_take.rs"]
mod native_traffic_take;
#[cfg(target_arch="wasm32")]
mod native_police_support{pub(crate) use crate::native_police::sight::clear;}
#[cfg(target_arch="wasm32")]
mod native_traffic{pub(crate) use crate::traffic::shared::*;}
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_crowd.rs"]
#[allow(dead_code,reason="Shared Source callbacks include later pedestrian/service arrival consumers")]
mod native_crowd;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_motion_bridge.rs"]
#[allow(dead_code,reason="The same Source bridge exposes later service/rail adapters")]
mod native_motion_bridge;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_people_view.rs"]
#[allow(dead_code,reason="Shared FigureKit conversion and full pedestrian coordinator")]
mod native_people_view;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_cycle_view.rs"]
#[allow(dead_code,reason="Shared mounted and ejected Source picture owner")]
mod native_cycle_view;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_bag_placement.rs"]
mod native_bag_placement;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_car_environment.rs"]
#[allow(dead_code,reason="Native Original/staging diagnostics remain alongside the shared authentic area classifier")]
mod native_car_environment;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_funicular_passenger.rs"]
#[allow(dead_code,reason="Shared contact credential keeps unrelated transport constructors private")]
mod native_funicular_passenger;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_person_contacts.rs"]
#[allow(dead_code,reason="Shared actual person pass retains independent service/transit adapters")]
mod native_person_contacts;


#[cfg(target_arch = "wasm32")]
mod settings;
#[cfg(target_arch = "wasm32")]
mod eye;
#[cfg(target_arch = "wasm32")]
mod minimap;
#[cfg(target_arch = "wasm32")]
mod cockpit;
#[cfg(target_arch = "wasm32")]
mod car_environment;
#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_umbrella_picture.rs"]
mod umbrella_picture;
#[cfg(target_arch="wasm32")]
mod umbrellas;
#[cfg(target_arch="wasm32")]
mod spray;
#[cfg(target_arch="wasm32")]
mod mist;
#[cfg(target_arch="wasm32")]
mod mist_volume;
#[cfg(target_arch = "wasm32")]
mod browser {
    use anyhow::{Result, anyhow, ensure};
    use sop_world::{AssetSource, MAX_ASSET_BYTES, validate_path};
    use wasm_bindgen::{JsCast, prelude::*};
    use wasm_bindgen_futures::JsFuture;
    pub struct FetchAssets(pub String);
    impl AssetSource for FetchAssets {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            self.read_limited(path,None,MAX_ASSET_BYTES,false).await?.ok_or_else(||anyhow!("required asset absent: {path}"))
        }
        async fn read_optional(&self,path:&str)->Result<Option<Vec<u8>>>{self.read_limited(path,None,MAX_ASSET_BYTES,true).await}
    }
    impl FetchAssets {
        pub(crate) async fn read_bounded(&self,path:&str,limit:usize)->Result<Vec<u8>>{
            self.read_limited(path,None,limit,false).await?.ok_or_else(||anyhow!("required asset absent: {path}"))
        }
        pub(crate) async fn read_limited(&self,path:&str,signal:Option<&JsValue>,limit:usize,optional:bool)->Result<Option<Vec<u8>>> {
            ensure!(limit>0&&limit<=MAX_ASSET_BYTES,"asset reader limit");
            validate_path(path)?;
            let url = format!("{}/{path}", self.0.trim_end_matches('/'));
            let window = web_sys::window().ok_or_else(|| anyhow!("no browser window"))?;
            let init=js_sys::Object::new();
            if let Some(signal)=signal {js_sys::Reflect::set(&init,&JsValue::from_str("signal"),signal).map_err(|e|anyhow!("fetch signal: {e:?}"))?;}
            let fetch:js_sys::Function=js_sys::Reflect::get(&window,&JsValue::from_str("fetch")).map_err(|e|anyhow!("fetch function: {e:?}"))?.unchecked_into();
            let pending=fetch.call2(&window,&JsValue::from_str(&url),&init).map_err(|e|anyhow!("fetch request: {e:?}"))?;
            let response: web_sys::Response = JsFuture::from(js_sys::Promise::from(pending))
                .await
                .map_err(|e| anyhow!("fetch {url}: {e:?}"))?
                .dyn_into()
                .map_err(|_| anyhow!("invalid fetch response"))?;
            if optional&&response.status()==404{return Ok(None);}
            ensure!(response.ok(), "GET {url}: HTTP {}", response.status());
            let Some(body) = response.body() else {
                return Ok(Some(Vec::new()));
            };
            let reader: web_sys::ReadableStreamDefaultReader = body
                .get_reader()
                .dyn_into()
                .map_err(|e| anyhow!("response reader {url}: {e:?}"))?;
            // Cancel/release even when the requesting Rust future is dropped.
            let reader = AssetReader(reader);
            let mut out = Vec::new();
            loop {
                let part: web_sys::ReadableStreamReadResult = JsFuture::from(reader.0.read())
                    .await
                    .map_err(|e| anyhow!("read {url}: {e:?}"))?
                    .unchecked_into();
                if part.get_done() == Some(true) {
                    return Ok(Some(out));
                }
                let chunk: js_sys::Uint8Array = part
                    .get_value()
                    .dyn_into()
                    .map_err(|e| anyhow!("invalid asset chunk {url}: {e:?}"))?;
                let length = out
                    .len()
                    .checked_add(chunk.length() as usize)
                    .filter(|&n| n <= limit)
                    .ok_or_else(|| anyhow!("asset exceeds byte budget: {url}"))?;
                if length > out.capacity() {
                    let capacity = length
                        .max(out.capacity().saturating_mul(2))
                        .min(limit);
                    out.try_reserve_exact(capacity - out.len())
                        .map_err(|e| anyhow!("asset allocation {url}: {e}"))?;
                }
                let previous = out.len();
                out.resize(length, 0);
                chunk.copy_to(&mut out[previous..]);
            }
        }
    }
    // The browser may have queued network data; never retain its reader after
    // completion, oversize/error refusal or cancellation of the owning request.
    struct AssetReader(web_sys::ReadableStreamDefaultReader);
    impl Drop for AssetReader {
        fn drop(&mut self) {
            let reader = self.0.clone();
            let cancelled = reader.cancel();
            reader.release_lock();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(cancelled).await;
            });
        }
    }
    #[wasm_bindgen]
    pub async fn inspect_tile(base: String, i: i32, j: i32) -> Result<String, JsValue> {
        let scene = sop_app::load_scene(&FetchAssets(base), i, j)
            .await
            .map_err(|e| JsValue::from_str(&format!("{e:#}")))?;
        Ok(format!(
            "{} {i}_{j}: {} terrain, {} IPR triangles",
            scene.index.area, scene.terrain_triangles, scene.building_triangles
        ))
    }
}

#[cfg(target_arch="wasm32")]
pub mod body_picture;

#[cfg(target_arch="wasm32")]
#[path="../../sop-native/src/native_cycle_take.rs"]
mod native_cycle_take;
