//! Source Traffic.spawn's lorry junction callback, using the same actual route
//! and session cursor. A missing lorry exit keeps Route's ordinary fallback.
use super::*;
use std::cell::RefCell;
fn pick(
    random: &mut dyn FnMut() -> f64,
    options: &[Arc<DriveEdge>],
) -> Result<Option<Arc<DriveEdge>>, NetworkError> {
    let count = options.iter().filter(|e| lorry_road(e)).count();
    if count == 0 {
        return Ok(None);
    }
    let index = (sample(random)? * count as f64).floor() as usize;
    Ok(options.iter().filter(|e| lorry_road(e)).nth(index).cloned())
}
pub(super) fn new_route(
    g: &DriveGraph,
    edge: Arc<DriveEdge>,
    station: f64,
    random: &mut dyn FnMut() -> f64,
) -> Result<Route, NetworkError> {
    let cursor = RefCell::new(random);
    let mut draw = || (*cursor.borrow_mut())();
    let mut callback =
        |_: &Arc<DriveEdge>, opts: &[Arc<DriveEdge>]| pick(&mut **cursor.borrow_mut(), opts);
    Route::new_with_checked_pick(
        g,
        edge,
        station,
        &mut RouteChoice {
            random: &mut draw,
            pick: None,
        },
        RouteOptions {
            main: false,
            lean: false,
        },
        SearchLimits::default(),
        &mut callback,
    )
}
pub(super) fn advance(
    route: &mut Route,
    g: &DriveGraph,
    distance: f64,
    random: &mut dyn FnMut() -> f64,
) -> Result<PathPoint, NetworkError> {
    let cursor = RefCell::new(random);
    let mut draw = || (*cursor.borrow_mut())();
    let mut callback =
        |_: &Arc<DriveEdge>, opts: &[Arc<DriveEdge>]| pick(&mut **cursor.borrow_mut(), opts);
    route.advance_with_checked_pick(
        g,
        distance,
        &mut RouteChoice {
            random: &mut draw,
            pick: None,
        },
        &mut callback,
    )
}
