//! Render the same native station pass without loading city tiles.
#[path = "../src/miru/draw.rs"]
mod draw;
#[path = "../src/miru/layout.rs"]
mod layout;
#[path = "../src/miru/mesh.rs"]
mod mesh;
use glam::vec3;
use wgpu::*;
fn main() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let adapter = rt
        .block_on(Instance::default().request_adapter(&Default::default()))
        .unwrap();
    let (d, q) = rt
        .block_on(adapter.request_device(&Default::default()))
        .unwrap();
    let format = TextureFormat::Rgba8Unorm;
    let mut draw = draw::Draw::new(&d, format, mesh::Mesh::station(&layout::Layout::new()));
    let size = Extent3d {
        width: 896,
        height: 504,
        depth_or_array_layers: 1,
    };
    let color = d.create_texture(&TextureDescriptor {
        label: None,
        size,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        view_formats: &[],
    });
    let read = d.create_buffer(&BufferDescriptor {
        label: None,
        size: 896 * 504 * 4,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../screenshots/miru");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, p, yaw, pitch, top) in [
        ("platform", vec3(276., 6., -43.3), 0.38, 0., false),
        ("hall", vec3(263., 0., -43.3), 0., 0., false),
        ("stairs", vec3(189., 0., -1.732), 0., -0.5, false),
        ("entry", vec3(142., 0., 0.), 0., 0., false),
        ("top", vec3(275., 0., -43.3), 0., 0., true),
        ("exits", vec3(126., -10., 0.), 0., 0., true),
    ] {
        draw.render(
            &d,
            &q,
            &color.create_view(&Default::default()),
            [896, 504],
            &draw::View {
                p,
                yaw,
                pitch,
                top,
                time: 0.,
            },
        );
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            color.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(896 * 4),
                    rows_per_image: None,
                },
            },
            size,
        );
        q.submit([enc.finish()]);
        read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        let mut png = png::Encoder::new(
            std::fs::File::create(dir.join(format!("{name}.png"))).unwrap(),
            896,
            504,
        );
        png.set_color(png::ColorType::Rgba);
        png.write_header()
            .unwrap()
            .write_image_data(&read.slice(..).get_mapped_range().unwrap())
            .unwrap();
        read.unmap();
    }
}
#[cfg(test)]
#[path = "../src/miru/tests.rs"]
mod tests;
