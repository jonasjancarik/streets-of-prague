// Same dense source uniform tables; never initialize local arrays per pixel.
struct FacadeTables {values:array<vec4<f32>,136>};
@group(1) @binding(10) var<uniform> tables:FacadeTables;
fn table_at(i:u32)->f32{return tables.values[i/4u][i%4u];}
fn f_up(i:u32)->f32{return table_at(0u+i);}
fn f_door(i:u32)->f32{return table_at(84u+i);}
fn f_wall(i:u32)->f32{return table_at(126u+i);}
fn f_mod(i:u32)->f32{return table_at(182u+i);}
fn f_panel(i:u32)->f32{return table_at(196u+i);}
fn f_elevation(i:u32)->f32{return table_at(244u+i);}
fn f_street_width(i:u32)->f32{return table_at(384u+i);}
fn f_bay(i:u32)->f32{return table_at(528u+i);}
fn f_ground(i:u32)->f32{return table_at(533u+i);}
fn f_storey(i:u32)->f32{return table_at(538u+i);}
