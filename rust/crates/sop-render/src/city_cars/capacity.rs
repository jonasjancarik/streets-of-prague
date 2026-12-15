//! Census-funded logical car pictures. The detailed/physical1024 bank is unchanged.
use super::*;
use crate::city_cars::near::{self, NearView};
use crate::{Renderer, RendererOwner};
use std::fmt;

#[derive(Debug)]
pub struct NearCapacity {
    pub selected: usize,
}
impl fmt::Display for NearCapacity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "selected near car capacity: {} > {}",
            self.selected, MAX_INSTANCES
        )
    }
}
impl std::error::Error for NearCapacity {}
#[derive(Clone, Copy)]
pub struct Selection {
    pub id: Option<sop_core::city_identity::CityActorId>,
    pub position: [f64; 2],
    pub ordinary: bool,
}
#[derive(Clone, Copy)]
pub struct Quote {
    pub count: usize,
    pub cpu_bytes: usize,
    pub gpu_bytes: usize,
}
/// The same typed cold quote, usable before a replacement device is created.
/// Requests still revalidate the real installed model, device limits and bytes.
pub fn quote(count: usize, near: bool) -> Result<Quote> {
    ensure!(
        (MAX_INSTANCES..=MAX_CANDIDATES).contains(&count),
        "logical car census exceeds existing candidate work bound"
    );
    let cpu_bytes = size_of::<Request>()
        + size_of::<Ready>()
        + count * (size_of::<Tagged>() + size_of::<Packed>()) + impacts::bytes(count)
        + if near {
            near::LogicalCapacity::bytes(count)
        } else {
            0
        };
    Ok(Quote {
        count,
        cpu_bytes,
        gpu_bytes: (count * INSTANCE_BYTES + impacts::bytes(count)) * 2,
    })
}
pub struct Request {
    impact_layout:wgpu::BindGroupLayout,
    device: wgpu::Device,
    owner: RendererOwner,
    generation: u64,
    near_model: Option<sop_world::models::ModelIdentity>,
    quote: Quote,
}
pub struct Ready {
    impacts:impacts::Bank,
    owner: RendererOwner,
    generation: u64,
    near_model: Option<sop_world::models::ModelIdentity>,
    count: usize,
    buffer: wgpu::Buffer,
    scratch: Vec<Tagged>,
    packed: Vec<Packed>,
    near: Option<near::LogicalCapacity>,
}
fn vector<T>(count: usize) -> Result<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(count)?;
    ensure!(out.capacity() == count, "logical car allocated census");
    Ok(out)
}
impl Request {
    pub async fn prepare(self) -> Result<Ready> {
        let count = self.quote.count;
        let scratch = vector(count)?;
        let packed = vector(count)?;
        let near = self
            .near_model
            .as_ref()
            .map(|_| near::LogicalCapacity::new(count))
            .transpose()?;
        let rows=impacts::Bank::allocate(count)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let impacts=impacts::Bank::new(&self.device,rows,Some(self.impact_layout));
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paid complete logical city car census80"),
            size: (count * INSTANCE_BYTES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Pop both scopes synchronously/LIFO before yielding to any other GPU job.
        let v = validation.pop();
        let o = oom.pop();
        let v = v.await;
        let o = o.await;
        ensure!(
            v.is_none() && o.is_none(),
            "logical car buffer preparation refused: {v:?} {o:?}"
        );
        Ok(Ready {
            impacts,
            owner: self.owner,
            generation: self.generation,
            near_model: self.near_model,
            count,
            buffer,
            scratch,
            packed,
            near,
        })
    }
}
impl Ready {
    pub fn current(&self, r: &Renderer) -> bool {
        self.owner.current(r)
            && self.generation == r.source_generation
            && match (&self.near_model, &r.near_city_cars) {
                (None, None) => true,
                (Some(m), Some(n)) => m.same_asset(n.model_identity()),
                _ => false,
            }
    }
}
impl Renderer {
    /// Actual retained grown vectors and the current full-prefix buffer/Queue
    /// payload. No new Request/Ready/old-vector preparation scratch is quoted.
    pub fn retained_city_car_capacity_bytes(&self)->Result<(usize,usize)>{
        let Some(far)=&self.city_cars else{return Ok((0,0))};
        if far.frame.scratch.capacity()<=MAX_INSTANCES{return Ok((0,0));}
        ensure!(far.frame.scratch.capacity()<=MAX_CANDIDATES&&far.frame.packed.capacity()<=MAX_CANDIDATES,"retained car picture capacity bound");
        let near=self.near_city_cars.as_ref().filter(|n|n.logical_capacity()>MAX_INSTANCES).map_or(0,|n|n.logical_retained_cpu_bytes());
        let cpu=far.impacts.bytes()+far.frame.scratch.capacity()*size_of::<Tagged>()+far.frame.packed.capacity()*size_of::<Packed>()+near;
        Ok((cpu,(usize::try_from(far.instances.size())?+far.impacts.bytes()).checked_mul(2).context("retained car buffer and Queue invoice")?))
    }
    pub fn city_car_logical_capacity(&self) -> usize {
        self.city_cars
            .as_ref()
            .map_or(0, |f| f.frame.scratch.capacity())
            .min(
                self.near_city_cars
                    .as_ref()
                    .map_or(usize::MAX, |n| n.logical_capacity()),
            )
    }
    pub fn city_car_capacity_quote(&self, count: usize) -> Result<Quote> {
        let quote = quote(count, self.near_city_cars.is_some())?;
        ensure!(
            (count * INSTANCE_BYTES) as u64 <= self.device.limits().max_buffer_size,
            "logical car buffer device bound"
        );
        Ok(quote)
    }
    pub fn city_car_capacity_request(&self, quote: Quote) -> Result<Request> {
        ensure!(
            self.city_cars.is_some(),
            "logical car source bank unprepared"
        );
        let expected = self.city_car_capacity_quote(quote.count)?;
        ensure!(
            expected.cpu_bytes == quote.cpu_bytes && expected.gpu_bytes == quote.gpu_bytes,
            "logical car exact paid quote"
        );
        Ok(Request {
            impact_layout:self.city_cars.as_ref().unwrap().impacts.layout.clone(),
            device: self.device.clone(),
            owner: self.owner_stamp(),
            generation: self.source_generation,
            near_model: self
                .near_city_cars
                .as_ref()
                .map(|n| n.model_identity().clone()),
            quote,
        })
    }
    pub fn install_city_car_capacity(&mut self, mut next: Ready) -> Result<()> {
        ensure!(
            next.current(self),
            "logical car capacity renderer/model changed"
        );
        ensure!(
            self.city_car_logical_capacity() <= next.count,
            "logical car stale smaller capacity"
        );
        let far = self
            .city_cars
            .as_ref()
            .context("logical car far bank absent")?;
        ensure!(
            far.frame.scratch.len() <= next.scratch.capacity()
                && far.frame.packed.len() <= next.packed.capacity(),
            "logical car retained picture overflow"
        );
        next.impacts.grow_from(&far.impacts,&self.queue);
        next.scratch.extend_from_slice(&far.frame.scratch);
        next.packed.extend_from_slice(&far.frame.packed);
        // Preserve the complete accepted picture before exposing the new buffer.
        if !next.packed.is_empty() {
            self.queue
                .write_buffer(&next.buffer, 0, bytemuck::cast_slice(&next.packed));
        }
        if let Some(data) = next.near {
            self.near_city_cars
                .as_mut()
                .unwrap()
                .install_logical(data)?;
        }
        let far = self.city_cars.as_mut().unwrap();
        far.frame.scratch = next.scratch;
        far.frame.packed = next.packed;
        far.instances = next.buffer;
        far.impacts=next.impacts;
        Ok(())
    }
    pub fn preflight_city_car_near(
        &self,
        camera: Camera,
        view: NearView,
        candidates: impl IntoIterator<Item = Selection>,
        player: Option<&near::player::DrivenInstance>,
    ) -> Result<()> {
        if let Some(n) = &self.near_city_cars {
            n.preflight_selection(camera, view, candidates, player)?;
        }
        Ok(())
    }
}
