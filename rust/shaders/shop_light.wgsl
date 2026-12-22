// Light behind a shop window, shared by the kit, its glass and the goods. Needs `light` alone.
// The lamps inside a shop: spots every metre or so along the window, and the room's own light.
fn shop_tint()->vec3<f32>{return vec3(1.,.74,.45);}
fn shop_lamps(n:vec3<f32>,wall:vec3<f32>,x:f32,open:f32)->mat2x3<f32>{
 let along=vec3(wall.z,0.,-wall.x);let swing=(fract(x*.95)-.5)/.95;
 let pool=mix(.42,1.25,exp(-swing*swing*9.));
 let to=normalize(along*swing+vec3(0.,1.7,0.)+wall*.35);let level=open*mix(.32,1.,light.control.z);
 let around=.22+.16*max(dot(n,-wall),0.)+.10*max(n.y,0.);
 return mat2x3(shop_tint()*((max(dot(n,to),0.)*pool*1.9+around)*level),to*level*pool);
}
// What goods in the window mirror: the street over their shoulder, and behind them the dim
// room under its lit ceiling. Without it metal is black and glaze is chalk.
fn shop_around(r:vec3<f32>,wall:vec3<f32>,rough:f32,open:f32)->vec3<f32>{
 let soft=.08+rough*.9;let front=smoothstep(-soft,soft+.25,dot(r,wall));
 let street=mix(light.ground.rgb*.45,light.sky.rgb*.9,smoothstep(-.1-soft,.3+soft,r.y))*.3183;
 let room=shop_tint()*(open*mix(.32,1.,light.control.z)*mix(.10,.55,smoothstep(-soft,soft,r.y)));
 return mix(room,street,front*.85);
}
