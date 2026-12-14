//! The source game's WGS84 local transverse Mercator, centred on bbox_wgs84.
//! Port of the installed Proj4js etmerc/common routines; fixed WGS84, k=1 and
//! zero false offsets, matching main.ts/dev.ts. Tile `origin` is not a CRS offset.
/*
Copyright (c) 2014, Mike Adair, Richard Greenwood, Didier Richard, Stephen Irons,
Olivier Terral and Calvin Metcalf (Proj4js).

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:
The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
*/
use anyhow::{Result, ensure};
pub mod poster;
pub mod poster_sheet;
const A: f64 = 6_378_137.;
#[derive(Clone, Debug)]
pub struct LocalProjection {
    bbox: [f64; 4],
    lon0: f64,
    cbg: [f64; 6],
    cgb: [f64; 6],
    utg: [f64; 6],
    gtu: [f64; 6],
    qn: f64,
    zb: f64,
}
impl LocalProjection {
    pub fn new(bbox: [f64; 4]) -> Result<Self> {
        let [w, s, e, north] = bbox;
        ensure!(
            bbox.iter().all(|v| v.is_finite())
                && -180. <= w
                && w < e
                && e <= 180.
                && -90. < s
                && s < north
                && north < 90.,
            "invalid geographic map bounds"
        );
        let lon0 = ((w + e) / 2.).to_radians();
        let lat0 = ((s + north) / 2.).to_radians();
        let b = (1. - 1. / 298.257223563) * A;
        let a2 = A * A;
        let es = (a2 - b * b) / a2;
        let f = es / (1. + (1. - es).sqrt());
        let n = f / (2. - f);
        let mut np = n;
        let mut cgb = [0.; 6];
        let mut cbg = [0.; 6];
        let mut utg = [0.; 6];
        let mut gtu = [0.; 6];
        cgb[0] = n
            * (2.
                + n * (-2. / 3.
                    + n * (-2. + n * (116. / 45. + n * (26. / 45. + n * (-2854. / 675.))))));
        cbg[0] = n
            * (-2.
                + n * (2. / 3.
                    + n * (4. / 3. + n * (-82. / 45. + n * (32. / 45. + n * (4642. / 4725.))))));
        np *= n;
        cgb[1] = np
            * (7. / 3.
                + n * (-8. / 5. + n * (-227. / 45. + n * (2704. / 315. + n * (2323. / 945.)))));
        cbg[1] = np
            * (5. / 3.
                + n * (-16. / 15. + n * (-13. / 9. + n * (904. / 315. + n * (-1522. / 945.)))));
        np *= n;
        cgb[2] = np * (56. / 15. + n * (-136. / 35. + n * (-1262. / 105. + n * (73814. / 2835.))));
        cbg[2] = np * (-26. / 15. + n * (34. / 21. + n * (8. / 5. + n * (-12686. / 2835.))));
        np *= n;
        cgb[3] = np * (4279. / 630. + n * (-332. / 35. + n * (-399572. / 14175.)));
        cbg[3] = np * (1237. / 630. + n * (-12. / 5. + n * (-24832. / 14175.)));
        np *= n;
        cgb[4] = np * (4174. / 315. + n * (-144838. / 6237.));
        cbg[4] = np * (-734. / 315. + n * (109598. / 31185.));
        np *= n;
        cgb[5] = np * (601676. / 22275.);
        cbg[5] = np * (444337. / 155925.);
        np = n * n;
        let qn = 1. / (1. + n) * (1. + np * (1. / 4. + np * (1. / 64. + np / 256.)));
        utg[0] = n
            * (-0.5
                + n * (2. / 3.
                    + n * (-37. / 96.
                        + n * (1. / 360. + n * (81. / 512. + n * (-96199. / 604800.))))));
        gtu[0] = n
            * (0.5
                + n * (-2. / 3.
                    + n * (5. / 16.
                        + n * (41. / 180. + n * (-127. / 288. + n * (7891. / 37800.))))));
        utg[1] = np
            * (-1. / 48.
                + n * (-1. / 15.
                    + n * (437. / 1440. + n * (-46. / 105. + n * (1118711. / 3870720.)))));
        gtu[1] = np
            * (13. / 48.
                + n * (-3. / 5.
                    + n * (557. / 1440. + n * (281. / 630. + n * (-1983433. / 1935360.)))));
        np *= n;
        utg[2] = np * (-17. / 480. + n * (37. / 840. + n * (209. / 4480. + n * (-5569. / 90720.))));
        gtu[2] = np
            * (61. / 240. + n * (-103. / 140. + n * (15061. / 26880. + n * (167603. / 181440.))));
        np *= n;
        utg[3] = np * (-4397. / 161280. + n * (11. / 504. + n * (830251. / 7257600.)));
        gtu[3] = np * (49561. / 161280. + n * (-179. / 168. + n * (6601661. / 7257600.)));
        np *= n;
        utg[4] = np * (-4583. / 161280. + n * (108847. / 3991680.));
        gtu[4] = np * (34729. / 80640. + n * (-3418889. / 1995840.));
        np *= n;
        utg[5] = np * (-20648693. / 638668800.);
        gtu[5] = np * (212378941. / 319334400.);
        let z = gatg(&cbg, lat0);
        let zb = -qn * (z + clens(&gtu, 2. * z));
        Ok(Self {
            bbox,
            lon0,
            cbg,
            cgb,
            utg,
            gtu,
            qn,
            zb,
        })
    }
    pub fn contains(&self, lon: f64, lat: f64) -> bool {
        let [w, s, e, n] = self.bbox;
        lon > w && lon < e && lat > s && lat < n
    }
    pub fn to_local(&self, lon: f64, lat: f64) -> Result<[f64; 2]> {
        ensure!(
            lon.is_finite()
                && lat.is_finite()
                && (-180. ..=180.).contains(&lon)
                && (-90. ..=90.).contains(&lat),
            "invalid geographic point"
        );
        let mut ce = adjust_lon(lon.to_radians() - self.lon0);
        let mut cn = gatg(&self.cbg, lat.to_radians());
        let sin_cn = cn.sin();
        let cos_cn = cn.cos();
        let sin_ce = ce.sin();
        let cos_ce = ce.cos();
        cn = sin_cn.atan2(cos_ce * cos_cn);
        ce = (sin_ce * cos_cn).atan2(hypot(sin_cn, cos_cn * cos_ce));
        ce = asinhy(ce.tan());
        let tmp = clens_complex(&self.gtu, 2. * cn, 2. * ce);
        cn += tmp[0];
        ce += tmp[1];
        ensure!(
            ce.abs() <= 2.623395162778,
            "point outside transverse Mercator domain"
        );
        let out = [A * (self.qn * ce), A * (self.qn * cn + self.zb)];
        ensure!(
            out.iter().all(|v| v.is_finite()),
            "nonfinite projected point"
        );
        Ok(out)
    }
    pub fn to_lon_lat(&self, x: f64, y: f64) -> Result<[f64; 2]> {
        ensure!(x.is_finite() && y.is_finite(), "invalid map point");
        let mut ce = x * (1. / A) / self.qn;
        let mut cn = (y * (1. / A) - self.zb) / self.qn;
        ensure!(
            ce.abs() <= 2.623395162778,
            "point outside transverse Mercator domain"
        );
        let tmp = clens_complex(&self.utg, 2. * cn, 2. * ce);
        cn += tmp[0];
        ce += tmp[1];
        ce = sinh(ce).atan();
        let sin_cn = cn.sin();
        let cos_cn = cn.cos();
        let sin_ce = ce.sin();
        let cos_ce = ce.cos();
        cn = (sin_cn * cos_ce).atan2(hypot(sin_ce, cos_ce * cos_cn));
        ce = sin_ce.atan2(cos_ce * cos_cn);
        let out = [
            adjust_lon(ce + self.lon0).to_degrees(),
            gatg(&self.cgb, cn).to_degrees(),
        ];
        ensure!(
            out.iter().all(|v| v.is_finite()),
            "nonfinite geographic point"
        );
        Ok(out)
    }
}
#[allow(clippy::approx_constant)] // Preserve Proj4js SPI's intentional sign-boundary tolerance.
fn adjust_lon(x: f64) -> f64 {
    if x.abs() <= 3.14159265359 {
        x
    } else {
        x - x.signum() * std::f64::consts::TAU
    }
}
fn hypot(x: f64, y: f64) -> f64 {
    let x = x.abs();
    let y = y.abs();
    let a = x.max(y);
    let b = x.min(y) / if a != 0. { a } else { 1. };
    a * (1. + b * b).sqrt()
}
fn sinh(x: f64) -> f64 {
    let r = x.exp();
    (r - 1. / r) / 2.
}
fn cosh(x: f64) -> f64 {
    let r = x.exp();
    (r + 1. / r) / 2.
}
fn asinhy(x: f64) -> f64 {
    let y = x.abs();
    let y = y * (1. + y / (hypot(1., y) + 1.));
    let z = (1. + y) - 1.;
    let y = if z == 0. { y } else { y * (1. + y).ln() / z };
    if x < 0. { -y } else { y }
}
fn gatg(pp: &[f64; 6], b: f64) -> f64 {
    let r = 2. * (2. * b).cos();
    let mut h1 = pp[5];
    let mut h2 = 0.;
    for i in (0..5).rev() {
        let h = -h2 + r * h1 + pp[i];
        h2 = h1;
        h1 = h;
    }
    b + h1 * (2. * b).sin()
}
fn clens(pp: &[f64; 6], arg: f64) -> f64 {
    let r = 2. * arg.cos();
    let mut h1 = pp[5];
    let mut h2 = 0.;
    for i in (0..5).rev() {
        let h = -h2 + r * h1 + pp[i];
        h2 = h1;
        h1 = h;
    }
    arg.sin() * h1
}
fn clens_complex(pp: &[f64; 6], real: f64, imag: f64) -> [f64; 2] {
    let sr = real.sin();
    let cr = real.cos();
    let si = sinh(imag);
    let ci = cosh(imag);
    let r = 2. * cr * ci;
    let i = -2. * sr * si;
    let mut hr = pp[5];
    let mut hi1 = 0.;
    let mut hr1 = 0.;
    let mut hi = 0.;
    for j in (0..5).rev() {
        let hr2 = hr1;
        let hi2 = hi1;
        hr1 = hr;
        hi1 = hi;
        hr = -hr2 + r * hr1 - i * hi1 + pp[j];
        hi = -hi2 + i * hr1 + r * hi1;
    }
    let r = sr * ci;
    let i = cr * si;
    [r * hr - i * hi, r * hi + i * hr]
}
pub fn compass_from_heading(h: f64) -> Result<f64> {
    ensure!(h.is_finite(), "invalid heading");
    Ok((((90. - h * 180. / std::f64::consts::PI) % 360.) + 360.) % 360.)
}
pub fn heading_from_compass(compass: f64) -> Result<f64> {
    ensure!(compass.is_finite(), "invalid compass heading");
    Ok((90. - compass) * std::f64::consts::PI / 180.)
}
