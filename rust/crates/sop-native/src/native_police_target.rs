//! Source target reads the actual current body/support in either host.
use super::*;
pub fn target_body(game:&sop_core::play::Game,controlled:Option<(&Car,&Support)>,world:&impl Ground)->Result<police::Target,NetworkError>{
    let(point,support,velocity)=if game.driving{
        let(car,support)=controlled.ok_or(NetworkError::Invalid("police actual controlled target"))?;
        ([car.x,car.y],support,[car.vx,car.vy])
    }else{([game.walker.x,game.walker.y],&game.walker_support,[game.walker.vx,game.walker.vy])};
    if !world.ready(point[0],point[1]){return Err(NetworkError::Invalid("police actual target World"));}
    let level=support.level.ok_or(NetworkError::Invalid("police actual target level"))?;
    let result=police::Target{point,z:support.view(world).height(point[0],point[1]),level,velocity,speed:velocity[0].hypot(velocity[1]),in_car:game.driving,
        air:game.walker.flight.is_some()||level==sop_core::support::ROOFTOP,riding:false,
        duty:game.driving&&(CityVehicle::supported_police_body(&game.car)||CityVehicle::supported_ambulance_body(&game.car)||CityVehicle::supported_fire_body(&game.car))};
    result.validate()?;Ok(result)
}
