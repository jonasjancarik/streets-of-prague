# Remaining Native car environment consumers

Source `car.ts` chooses the common car material for Bus/Minibus and Truck/Artic, the distinct dustcart material for Garbage/Refuse, and `streetMaterials` for the detailed ambulance and Fire engine. `webgpu/vehicles.ts` applies the same area atlas, weather and lamp coating to these materials. Drivers, captions, beacons and crank parts have their own materials.

The four existing Native service banks now bind the **same** renderer car-environment owner in their previously empty group 2. They retain only its existing bind handle and an authenticated owner token; replacement and device/scene checks reject a stale bank. Main and the existing reflected/sun/local-shadow draws use that binding without new passes or camera state. GPU recovery prepares the normal banks again. Native packs area from each real full-ID car's f64 position before producing body poses, including service, owned, loose and restored bodies. The one picture cache begins before the first service lookup. No gameplay clock, lease, body, solver or RNG changes.

The Source distinctions are retained:

- General Bus/Minibus and Truck/Artic paint/glass use the common weather and coating; the passenger glass opacity is .7. Drivers and caption pictures remain Lambert/uncoated.
- Dustcart enamel uses direct specular .035 and shininess 18; its **reflection** factor is .055 dry to .23 wet. Genuine cab glazing keeps full coating. The factor no longer incorrectly dims the direct specular term. Refuse uses this actual same Garbage bank.
- Detailed ambulance/Fire livery has direct specular .07, with its Source raw-vertex brightness finish applied to the reflection term. The ordinary overhead/burnt body keeps the general material. Service glazing uses .48 opacity and full coating. Physical wheel animation, dents, flashes and emitted beacons remain unchanged.
- Formed Sedan's atmosphere profile reads the existing shared lamp lookup for diffuse light and `carCoat`; the base-light profile supplies zero local light. It allocates no lamp owner or map.

Root's bus-caption fix is preserved: uv gradients are computed at fragment entry and caption/roof samples use `textureSampleGrad`. The bus coat is also sampled before material branches/early returns; no fixed LOD or derivative suppression is used.

The public pose ABIs remain Bus368, heavy384 and medical/Fire464 bytes. No vertex, texture, pipeline-count, pose buffer, queue upload or GPU reservation grows. Four old/new owner-token pairs add **64 bytes** on the Native target, prepaid in the existing Streaming CPU admission and included in each bank's actual CPU status. The atlas and weather uniform remain their one existing owners. Shader assembly stays inside the existing preparation loans. The Render readiness status reports each bank's actual checked environment consumer.

Validation in this lane used metadata only: Native feature/default and Main-test declarations, Render production/test declarations and the existing cycle thin fixture passed against the coherent private e4/Source graph. The entire lane's retained metadata totals 140,637,451 bytes, below its150 MiB scratch limit. Script syntax and diff checks pass. No Cargo, rlib, game link, GPU run or visual acceptance was performed here.

Integration warm filters:

- `every_production_car_family_reads_the_environment_and_validates`
- `native_service_materials_keep_the_existing_resource_union_and_pose_abis` (actual Native storage profiles, same16 combined image/sampler bound and pose spans)
- `actual_road_pose_fallback_shaders_validate_and_emit_webgl300` (real Bus/formed ES300 transport, including the shared atlas and lamp lookup)
- `coherent_bus_shader_and_measured_caption_arrays`
- `complete_heavy_body_shadow_shader_is_coherent`
- existing Main `actual_ambulance_cold_body_and_retained_wheel_history_publish_without_a_device`

The existing bus, medical, Fire and heavy ordinary scenario checks now assert the checked shared consumer when its real bank/frame is ready. They keep the same controls, subject IDs, Eye/third/top views, save and recovery routes. Their combined executable views and shader execution remain OPEN until the integration owner runs them; this return does not relabel earlier acceptance.

The next visual audit should follow actual Source consumers rather than invent another car material registry. Dynamic country/sky-probe policy, complete browser family preparation and unrelated vehicle-family gaps remain in their owners' queues.
