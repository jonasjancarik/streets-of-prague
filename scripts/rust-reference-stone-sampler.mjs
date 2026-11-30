// Separate guarded root command. Importing the shared runner preserves its exact
// actual source loader, observer, canonical geometry/sampler and cleanup guards.
if(!process.argv.includes('--sampler-probe'))process.argv.push('--sampler-probe');
await import('./rust-reference-building-stone-gpu.mjs');
