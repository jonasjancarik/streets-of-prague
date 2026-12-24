//! Placing vertices from the eye, for families drawn far from the city's origin.
//! Surfaces that lie on one another must both be placed this way, or neither.

/// `eye_offset` and `eye_clip`; put it in front of the shader that calls them.
pub const WGSL: &str = include_str!("../../../shaders/eye_relative.wgsl");

/// Every `camera.view_projection*point` of a shader, taken by way of the eye. The two are the
/// same sum, but the plain one adds up numbers as large as the way to the map's middle: a
/// street clock four kilometres out had its hands and dial change places by centimetres.
/// All shaders pass here together, because surfaces lying on one another must agree.
pub(crate) fn place(source: std::borrow::Cow<'_, str>) -> std::borrow::Cow<'_, str> {
    const PRODUCT: &str = "camera.view_projection";
    let eye = ["eye:vec4<f32>", "eye: vec4<f32>", "eye : vec4<f32>"];
    let Some(at) = source.find("struct Camera") else { return source };
    let body = &source[at..];
    let body = &body[..body.find('}').unwrap_or(body.len())];
    if !eye.iter().any(|e| body.contains(e)) || source.contains("fn city_clip(") { return source; }
    // The hatch multiplies its matrices first.
    let written = source.replace("(camera.view_projection*car.model)*vec4(p,1.)", "camera.view_projection*(car.model*vec4(p,1.))");
    let (mut out, mut rest, mut found) = (String::with_capacity(source.len() + 512), &*written, false);
    while let Some(i) = rest.find(PRODUCT) {
        let (before, after) = rest.split_at(i);
        out.push_str(before);
        let tail = &after[PRODUCT.len()..];
        let operand = tail.trim_start().strip_prefix('*').map(str::trim_start).and_then(|t| Some((t, factor(t)?)));
        match operand {
            Some((t, n)) => {
                out.push_str("city_clip(");
                out.push_str(&t[..n]);
                out.push(')');
                rest = &t[n..];
                found = true;
            }
            None => {
                out.push_str(PRODUCT);
                rest = tail;
            }
        }
    }
    if !found { return source; }
    out.push_str(rest);
    out.push_str("\nfn city_clip(p:vec4<f32>)->vec4<f32>{return camera.view_projection*vec4(p.xyz-camera.eye.xyz*p.w,0.)+camera.view_projection*vec4(camera.eye.xyz,1.)*p.w;}\n");
    out.into()
}

/// Length of what the matrix is multiplied with: names, members, calls and indices, and any
/// further products (`pose.model*vec4(p,1.)`).
fn factor(text: &str) -> Option<usize> {
    let (mut depth, mut end) = (0usize, None);
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '.' | '*' | ' ' | '\n' => {}
            _ => { end = Some(i); break; }
        }
    }
    let n = text[..end?].trim_end().len();
    // A bare member is a matrix, whose product is not a place.
    (n > 0 && (text[..n].contains('(') || !text[..n].contains('.'))).then_some(n)
}

#[cfg(test)]
mod tests {
    use glam::{DMat4, DVec3, DVec4, Mat4, Vec3, Vec4};

    /// Spread of the depth error over a poster column, in metres at its distance.
    fn spread(model: Mat4, eye: DVec3, clip: impl Fn(Mat4, Vec3) -> Vec4) -> f64 {
        let target = model.w_axis.truncate().as_dvec3() + DVec3::Y * 1.7;
        let view = (DMat4::perspective_rh(0.96, 1.6, 0.2, 6000.) * DMat4::look_at_rh(eye, target, DVec3::Y)).as_mat4();
        let distance = eye.distance(target);
        let errors = (0..240).map(|i| {
            let a = f64::from(i) * 0.7;
            let p = DVec3::new(0.6 * a.cos(), 0.3 + f64::from(i % 27) * 0.1, 0.6 * a.sin()).as_vec3();
            let exact: DVec4 = view.as_dmat4() * (model.as_dmat4() * p.as_dvec3().extend(1.));
            let got = clip(view, p);
            (f64::from(got.z / got.w) - exact.z / exact.w) * distance * distance / 0.2
        });
        let (low, high) = errors.fold((f64::MAX, f64::MIN), |(l, h), e| (l.min(e), h.max(e)));
        high - low
    }

    #[test]
    fn products_go_by_way_of_the_eye() {
        let camera = "struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};";
        let place = |body: &str| super::place(format!("{camera}{body}").into()).into_owned();
        for (from, to) in [
            ("o.clip=camera.view_projection*vec4(p,1.);", "o.clip=city_clip(vec4(p,1.));"),
            ("out.clip = camera.view_projection * vec4(position, 1.0);", "out.clip = city_clip(vec4(position, 1.0));"),
            ("return camera.view_projection*p.model*vec4(local,1.);", "return city_clip(p.model*vec4(local,1.));"),
            ("return Out(camera.view_projection*world,world.xyz);", "return Out(city_clip(world),world.xyz);"),
            ("out.clip=(camera.view_projection*car.model)*vec4(p,1.);", "out.clip=city_clip((car.model*vec4(p,1.)));"),
            ("let m=camera.view_projection*car.model;", "let m=camera.view_projection*car.model;"),
            ("return camera.view_projection*vec4(a,1.)+camera.view_projection*vec4(b,0.);", "return city_clip(vec4(a,1.))+city_clip(vec4(b,0.));"),
        ] {
            assert!(place(from).contains(to), "{from}: {}", place(from));
        }
        let plain = "let x=camera.view_projection[0][0];o.clip=eye_clip(camera.view_projection,near,camera.eye.xyz);";
        assert_eq!(place(plain), format!("{camera}{plain}"));
        assert_eq!(super::place("struct Camera{view_projection:mat4x4<f32>};camera.view_projection*w;".into()), "struct Camera{view_projection:mat4x4<f32>};camera.view_projection*w;");
    }

    #[test]
    fn depth_holds_across_the_city() {
        let (mut plain, mut relative, mut placed) = (0f64, 0f64, 0f64);
        for turn in 0..12 {
            let a = f64::from(turn) * 0.53;
            let model = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(a as f32), Vec3::new(-4154.6, 9.09, -2505.7));
            let eye = model.w_axis.truncate().as_dvec3() + DVec3::new(8. * a.cos(), 1.65, 8. * a.sin());
            let e = eye.as_vec3();
            plain = plain.max(spread(model, eye, |view, p| view * (model * p.extend(1.))));
            // `city_clip`, for shaders that only know the finished place.
            placed = placed.max(spread(model, eye, |view, p| {
                let w = model * p.extend(1.);
                view * (w.truncate() - e).extend(0.) + view * e.extend(1.)
            }));
            relative = relative.max(spread(model, eye, |view, p| {
                let near = (model * p.extend(0.)).truncate() + (model.w_axis.truncate() - e);
                view * near.extend(0.) + view * e.extend(1.)
            }));
        }
        assert!(relative < 0.008, "{relative} m");
        assert!(placed < 0.008, "{placed} m");
        eprintln!("depth spread: plain {plain} m, by the eye {relative} m, finished place {placed} m");
        assert!(plain > 0.012, "the plain product is good enough now: {plain} m");
    }
}
