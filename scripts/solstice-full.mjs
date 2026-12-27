// Stage an isolated native workspace. Never change the game's normal dependency graph.
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync, symlinkSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
const lab = resolve('.night/full-game');
const upstream = resolve('docs/evidence/solstice');
const rev = '7f12a9e7e22088c67099092ba39b46b3bca509d1';
function link(src,dst) {
  if (!existsSync(dst)) symlinkSync(resolve(src),dst,process.platform==='win32'?'junction':'dir');
}
mkdirSync(lab+'/rust/crates',{recursive:true});
mkdirSync(lab+'/engine',{recursive:true});
// Use the original commit, even if the viewer experiment modified its checkout.
const git=(...args)=>execFileSync('git',['-C',upstream,...args],{encoding:'utf8'});
if(git('rev-parse','HEAD').trim()!==rev) throw Error('Expected Solstice '+rev);
for(const file of ['Cargo.toml','LICENSE','crates/solstice-render','crates/solstice-asset','crates/solstice-builder']){
  cpSync(upstream+'/'+file,lab+'/engine/'+file,{recursive:true});
}
for(const file of git('diff','--name-only',rev,'--','crates/solstice-render','crates/solstice-builder','crates/solstice-asset').trim().split('\n').filter(Boolean))
  writeFileSync(lab+'/engine/'+file,git('show',rev+':'+file));
for (const name of ['src','public','assets','scripts']) link(name,lab+'/'+name);
for (const name of ['assets','vendor','shaders','tests','third_party']) link('rust/'+name,lab+'/rust/'+name);
for(const name of ['Cargo.toml','Cargo.lock']) cpSync('rust/'+name,lab+'/rust/'+name);
for(const name of readdirSync('rust/crates')) {
  const dst=lab+'/rust/crates/'+name;
  if (name==='sop-native'||name==='sop-render') cpSync('rust/crates/'+name,dst,{recursive:true});
  else link('rust/crates/'+name,dst);
}
const render=lab+'/rust/crates/sop-render';
const edit=(file,old,value)=>{
  const text=readFileSync(file,'utf8').replaceAll('\r\n','\n');
  if (!text.includes(old)) throw Error('Missing hook '+old);
  writeFileSync(file,text.replace(old,()=>value));
};
edit(render+'/Cargo.toml','[dependencies]',`[dependencies]
solstice-render = { path = "../../../engine/crates/solstice-render" }
solstice-builder = { path = "../../../engine/crates/solstice-builder" }
solstice-asset = { path = "../../../engine/crates/solstice-asset" }
sol_glam = { package="glam",version="0.33" }`);
if(process.argv.includes('--deps'))process.exit(0);

cpSync('scripts/solstice-native.rs',render+'/src/full.rs');
edit(render+'/src/street_lamps/bank.rs','gather: u64,\n    ) -> Result<()> {\n        let s = self\n            .street_lamps',`gather: u64,
    ) -> Result<()> {
        crate::full::lamps(pools.iter().map(|p|(p.at,p.shape,p.colour)));
        let s = self
            .street_lamps`);
edit(render+'/src/lib.rs','pub mod source_scene;', 'pub mod source_scene;\nmod full;');
edit(render+'/src/close_facades.rs','impl Page {',`impl Page {
    pub(crate) fn lab_walls(&self)->Vec<Arc<Complete>> {
        self.ranges.iter().flat_map(|r|&r.walls).filter_map(|w|w.owner.upgrade()).collect()
    }`);
edit(render+'/src/city_cars.rs','impl CityCars {',`impl CityCars {
    pub(crate) fn lab_cars(&self)->impl Iterator<Item=(usize,[[f32;4];4])> + '_ {
        self.frame.scratch.iter().map(|r|(r.class,r.packed.model))
    }`);
edit(render+'/src/city_cars.rs','let bodies = CLASSES',`crate::full::traffic(source);
        let bodies = CLASSES`);
edit(lab+'/rust/crates/sop-native/src/main.rs','let acquire_clock = self.profiler.clock();\n                let (texture, worker_ms) = match gpu.surface.acquire()',`if let Some(stream) = self.streaming.as_ref() {
                    gpu.renderer.lab_prepare(&stream.cache, camera, self.scene_epoch);
                }
                let acquire_clock = self.profiler.clock();
                let (texture, worker_ms) = match gpu.surface.acquire()`);
const scene=render+'/src/source_scene.rs';
edit(lab+'/rust/crates/sop-native/src/main.rs','impl Drop for App {\n    fn drop(&mut self) {', 'impl Drop for App {\n    fn drop(&mut self) {\n        Renderer::lab_shutdown();');
edit(scene,'if extent.scaled(){gpu+=','if extent.scaled() || crate::full::enabled(){gpu+=');
edit(scene,'let encoded=if extent.scaled(){','let encoded=if extent.scaled() || crate::full::enabled(){');
const key='let start = self.profiling.then(Instant::now);\n        let mut stats = DrawStats::default();\n        #[cfg(not(target_arch="wasm32"))]\n        let visibility';
edit(scene,key,`if let Some((_,view,bind))=&target.encoded {
            if let Some(mut stats)=crate::full::draw(self,camera,packet.lighting.bytes(),view,[target.extent.width,target.extent.height],frame) {
                let mut encoder=self.device.create_command_encoder(&Default::default());
                {
                    let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{
                        label:Some("Solstice presentation and native overlays"),
                        color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:output.view,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],
                        ..Default::default()
                    });
                    let index=output.format.index();
                    pass.set_pipeline(&source.present[index]);
                    pass.set_bind_group(0,bind,&[]);
                    pass.draw(0..3,0..1);
                    if packet.overlays.minimap() && let Some(map)=&self.minimap {
                        stats.minimap_draws+=map.draw(&mut pass,output.format.format());
                    }
                    if packet.overlays.hud() && let Some(hud)=&self.hud {
                        pass.set_pipeline(&source.hud[index]);
                        pass.set_bind_group(0,&hud.fonts,&[]);
                        pass.set_vertex_buffer(0,hud.vertices.slice(..));
                        pass.draw(0..hud.state.foreground_end(hud.count),0..1);
                        stats.hud_draws+=1;
                    }
                }
                self.submit_with_source_people(poses,[encoder.finish()],&mut stats)?;
                *self.uploads.lock().unwrap()=(0,0);
                return Ok(stats);
            }
        }
        `+key);
console.log('Full renderer staged in '+lab);
