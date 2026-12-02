//! Source funicular.pushOut geometry, shared by actual civilian/external/SELF
//! consumers. This is a read-only three-car snapshot, never a movement owner.
use crate::network::NetworkError;
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub car: usize,
    pub point: [f64; 2],
    pub heading: f64,
    pub height: f64,
    pub slope: f64,
    pub velocity: [f64; 2],
    pub length: f64,
    pub width: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub epoch: u32,
    pub bodies: [Option<Body>; 3],
}
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub target: [f64; 2],
    pub normal: [f64; 2],
}
impl Body {
    pub fn circles(&self) -> Result<([[f64; 2]; 32], usize), NetworkError> {
        if !self.length.is_finite()
            || !self.width.is_finite()
            || self.width <= 0.
            || self.length < self.width
        {
            return Err(NetworkError::Invalid("actual funicular circle geometry"));
        }
        let end = self.length / 2. - self.width / 2.;
        let n = ((2. * end) / (self.width / 2.)).ceil().max(1.) as usize;
        if n >= 32 {
            return Err(NetworkError::Limit("actual funicular circle count"));
        }
        let mut points = [[0.; 2]; 32];
        let (sn, cs) = self.heading.sin_cos();
        for (i, q) in points.iter_mut().take(n + 1).enumerate() {
            let k = -end + 2. * end * i as f64 / n as f64;
            *q = [self.point[0] + cs * k, self.point[1] + sn * k];
        }
        Ok((points, n + 1))
    }
    pub fn hit(
        &self,
        point: [f64; 2],
        height: Option<f64>,
        radius: f64,
    ) -> Result<Option<Hit>, NetworkError> {
        if self.car >= 3
            || !self
                .point
                .into_iter()
                .chain(self.velocity)
                .chain([
                    self.heading,
                    self.height,
                    self.slope,
                    self.length,
                    self.width,
                    radius,
                ])
                .chain(point)
                .chain(height)
                .all(f64::is_finite)
            || self.length <= 0.
            || self.width <= 0.
            || self.width > self.length
            || radius <= 0.
        {
            return Err(NetworkError::Invalid("actual funicular person geometry"));
        }
        let dx = point[0] - self.point[0];
        let dy = point[1] - self.point[1];
        if dx.abs() > self.length && dy.abs() > self.length {
            return Ok(None);
        }
        let (sn, cs) = self.heading.sin_cos();
        let end = self.length / 2. - self.width / 2.;
        let along = (dx * cs + dy * sn).clamp(-end, end);
        if height.is_some_and(|h| (self.height + self.slope * along - h).abs() > 3.) {
            return Ok(None);
        }
        let q = [self.point[0] + cs * along, self.point[1] + sn * along];
        let nx = point[0] - q[0];
        let ny = point[1] - q[1];
        let d = nx.hypot(ny);
        let min = self.width / 2. + radius;
        if d >= min {
            return Ok(None);
        }
        let normal = if d < 1e-6 {
            let side = if -dx * sn + dy * cs < 0. { -1. } else { 1. };
            [-sn * side, cs * side]
        } else {
            [nx / d, ny / d]
        };
        Ok(Some(Hit {
            target: [q[0] + normal[0] * min, q[1] + normal[1] * min],
            normal,
        }))
    }
}
